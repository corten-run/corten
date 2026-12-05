package main

import (
	"context"
	"encoding/json"
	"errors"
	"io"
	"net"
	"net/http"
	"net/url"
	"strings"
	"time"

	"github.com/gin-gonic/gin"
)

func recordJSONEnd(decoder *json.Decoder) error {
	var extra json.RawMessage
	switch err := decoder.Decode(&extra); err {
	case io.EOF:
		return nil
	case nil:
		return errors.New("upstream record contains more than one JSON document")
	default:
		return err
	}
}

func recordSourceStatus(err error) int {
	if errors.Is(err, context.Canceled) {
		return http.StatusRequestTimeout
	}
	var timed net.Error
	if errors.Is(err, context.DeadlineExceeded) || errors.As(err, &timed) && timed.Timeout() {
		return http.StatusGatewayTimeout
	}
	return http.StatusBadGateway
}

func abortRecordPage(c *gin.Context, err error) {
	status := recordSourceStatus(err)
	c.Header("Cache-Control", "no-store")
	_ = c.Error(err)
	c.Abort()
	render(c, status, sourceErrorPage(http.StatusText(status)))
}

// upstreamIdle is how long a connection to an upstream (the catalog, marketplace and item API
// fixtures, all Node HTTP servers) may sit idle in the pool before a request opens a new one
// instead. Each answers `Keep-Alive: timeout=5` and closes a connection idle for those 5 s plus
// Node's 1 s buffer; a request written to a pooled connection as it closes is lost (the transport's
// default keeps an idle connection 90 s). The pool drops one a second under what the upstream
// advertises. This only changes the idle lifetime of the pooled clients.
const upstreamIdle = 4 * time.Second

type recordReadMode uint8

const (
	recordPage recordReadMode = iota
	recordAlert
	recordJSON
)

const recordSourceTimeout = 10 * time.Second

func newRecordHTTPClient() *http.Client {
	transport := http.DefaultTransport.(*http.Transport).Clone()
	transport.MaxIdleConnsPerHost = transport.MaxIdleConns
	transport.IdleConnTimeout = upstreamIdle
	return &http.Client{
		Transport: transport,
		// Bounds the entire read, including response headers and JSON body decoding.
		Timeout: recordSourceTimeout,
		CheckRedirect: func(*http.Request, []*http.Request) error {
			return http.ErrUseLastResponse
		},
	}
}

type recordJSONClient struct {
	transport *http.Transport
	timeout   time.Duration
}

type recordJSONProxyRequest struct{}

func newRecordJSONClient() *recordJSONClient {
	transport := http.DefaultTransport.(*http.Transport).Clone()
	transport.Protocols = new(http.Protocols)
	transport.Protocols.SetHTTP1(true)
	transport.DisableKeepAlives = true
	if proxy := transport.Proxy; proxy != nil {
		// NewClientConn's synthetic request omits the port, which matters to NO_PROXY.
		transport.Proxy = func(probe *http.Request) (*url.URL, error) {
			if request, ok := probe.Context().Value(recordJSONProxyRequest{}).(*http.Request); ok {
				return proxy(request)
			}
			return proxy(probe)
		}
	}
	return &recordJSONClient{transport, recordSourceTimeout}
}

func (c *recordJSONClient) Do(req *http.Request) (*http.Response, error) {
	ctx, cancel := context.WithTimeout(req.Context(), c.timeout)
	req = req.WithContext(ctx)
	// The pooled RoundTripper may keep a dial running after caller cancellation.
	// Dial synchronously, then send once on the connection we own.
	dial := context.WithValue(ctx, recordJSONProxyRequest{}, req)
	conn, err := c.transport.NewClientConn(dial, req.URL.Scheme, net.JoinHostPort(req.URL.Hostname(), req.URL.Port()))
	if err != nil {
		cancel()
		return nil, err
	}
	if err := ctx.Err(); err != nil {
		_ = conn.Close()
		cancel()
		return nil, err
	}
	req.Close = true
	res, err := conn.RoundTrip(req)
	if err != nil {
		_ = conn.Close()
		cancel()
		return nil, err
	}
	res.Body = &recordJSONBody{res.Body, conn, cancel}
	if res.StatusCode == http.StatusSwitchingProtocols {
		// An upgrade can hand the socket to Body, outside ClientConn's ownership.
		_ = res.Body.Close()
		return nil, errors.New("upstream record switched protocols")
	}
	if res.StatusCode != http.StatusOK {
		// Headers alone do not establish a complete missing/error response.
		if _, err := io.Copy(io.Discard, res.Body); err != nil {
			_ = res.Body.Close()
			return nil, err
		}
	}
	return res, nil
}

type recordJSONBody struct {
	io.ReadCloser
	conn   *http.ClientConn
	cancel context.CancelFunc
}

func (b *recordJSONBody) Close() error {
	err := b.ReadCloser.Close()
	_ = b.conn.Close()
	b.cancel()
	return err
}

func recordJSONMethods(r *gin.Engine) {
	r.HandleMethodNotAllowed = true
	r.NoMethod(func(c *gin.Context) {
		// Gin has already matched this path to a route for another method.
		if strings.HasPrefix(c.Request.URL.Path, "/api/catalog/") || strings.HasPrefix(c.Request.URL.Path, "/api/marketplace/") {
			c.Header("Allow", "GET, HEAD")
			c.Header("Cache-Control", "no-store")
			c.AbortWithStatusJSON(http.StatusMethodNotAllowed, gin.H{"error": "method not allowed"})
			return
		}
		// Preserve main's NoRoute representation for non-JSON routes.
		c.Header("Allow", "")
		render(c, http.StatusNotFound, notFoundPage())
	})
}
