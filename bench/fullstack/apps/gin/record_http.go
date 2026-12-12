package main

import (
	"context"
	"encoding/json"
	"errors"
	"io"
	"net"
	"net/http"
	"net/url"
	"slices"
	"strings"
	"sync"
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

const (
	recordSourceTimeout = 10 * time.Second
	recordJSONMaxIdle   = 1_000
)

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
	now       func() time.Time
	mu        sync.Mutex
	idle      []recordJSONIdle // oldest return first; each client belongs to one record source
}

type recordJSONOrigin struct{ scheme, host string }

type recordJSONIdle struct {
	conn   *http.ClientConn
	origin recordJSONOrigin
	since  time.Time
}

type recordJSONProxyRequest struct{}

func newRecordJSONClient() *recordJSONClient {
	transport := http.DefaultTransport.(*http.Transport).Clone()
	transport.Protocols = new(http.Protocols)
	transport.Protocols.SetHTTP1(true)
	if proxy := transport.Proxy; proxy != nil {
		// NewClientConn's synthetic request omits the port, which matters to NO_PROXY.
		transport.Proxy = func(probe *http.Request) (*url.URL, error) {
			if request, ok := probe.Context().Value(recordJSONProxyRequest{}).(*http.Request); ok {
				return proxy(request)
			}
			return proxy(probe)
		}
	}
	return &recordJSONClient{transport: transport, timeout: recordSourceTimeout, now: time.Now}
}

func (c *recordJSONClient) take(origin recordJSONOrigin) *http.ClientConn {
	for {
		c.mu.Lock()
		var retired []recordJSONIdle
		var candidate recordJSONIdle
		if len(c.idle) != 0 {
			cutoff := c.now().Add(-upstreamIdle)
			expired := 0
			for expired < len(c.idle) && !c.idle[expired].since.After(cutoff) {
				expired++
			}
			if expired != 0 {
				retired = slices.Clone(c.idle[:expired])
				c.idle = slices.Delete(c.idle, 0, expired)
			}
			if n := len(c.idle); n != 0 {
				candidate = c.idle[n-1]
				c.idle = slices.Delete(c.idle, n-1, n)
			}
		}
		c.mu.Unlock()
		for _, entry := range retired {
			_ = entry.conn.Close()
		}
		if candidate.conn == nil {
			return nil
		}
		if candidate.origin == origin && candidate.conn.Available() != 0 {
			return candidate.conn
		}
		_ = candidate.conn.Close()
	}
}

func (c *recordJSONClient) put(ctx context.Context, conn *http.ClientConn, origin recordJSONOrigin) {
	c.mu.Lock()
	if len(c.idle) < recordJSONMaxIdle {
		entry := recordJSONIdle{conn, origin, c.now()}
		if ctx.Err() == nil {
			c.idle = append(c.idle, entry)
			c.mu.Unlock()
			return
		}
	}
	c.mu.Unlock()
	_ = conn.Close()
}

func (c *recordJSONClient) Do(req *http.Request) (*http.Response, error) {
	ctx, cancel := context.WithTimeout(req.Context(), c.timeout)
	req = req.WithContext(ctx)
	origin := recordJSONOrigin{req.URL.Scheme, req.URL.Host}
	conn := c.take(origin)
	if conn == nil {
		// Dial synchronously so a cancelled caller can't leave a dial behind.
		dial := context.WithValue(ctx, recordJSONProxyRequest{}, req)
		var err error
		conn, err = c.transport.NewClientConn(dial, origin.scheme, net.JoinHostPort(req.URL.Hostname(), req.URL.Port()))
		if err != nil {
			cancel()
			return nil, err
		}
	}
	if err := ctx.Err(); err != nil {
		_ = conn.Close()
		cancel()
		return nil, err
	}
	// HTTP/1 ClientConn.RoundTrip only sends on this socket. Never enter
	// Transport.RoundTrip's retry loop or dial again after a send fails.
	res, err := conn.RoundTrip(req)
	if err != nil {
		_ = conn.Close()
		cancel()
		return nil, err
	}
	body := &recordJSONBody{
		ReadCloser: res.Body, conn: conn, pool: c, origin: origin, ctx: ctx, cancel: cancel,
	}
	if res.ProtoMajor == 1 && res.ProtoMinor == 1 && !res.Close {
		// The final read can populate or replace Trailer, even without a Trailer header.
		body.trailer = &res.Trailer
	}
	res.Body = body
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
	conn     *http.ClientConn
	pool     *recordJSONClient
	origin   recordJSONOrigin
	ctx      context.Context
	cancel   context.CancelFunc
	trailer  *http.Header // nil unless the response head allows reuse
	complete bool
}

func (b *recordJSONBody) Read(p []byte) (int, error) {
	n, err := b.ReadCloser.Read(p)
	if err == io.EOF {
		b.complete = true
	}
	return n, err
}

func (b *recordJSONBody) Close() error {
	conn := b.conn
	if conn == nil {
		return nil
	}
	b.conn = nil
	complete := b.complete && b.ctx.Err() == nil
	if !complete {
		// Do not let net/http drain an abandoned body for reuse.
		_ = conn.Close()
	}
	err := b.ReadCloser.Close()
	if complete {
		if err == nil && b.trailer != nil && len(*b.trailer) == 0 && conn.Available() != 0 {
			b.pool.put(b.ctx, conn, b.origin)
		} else {
			_ = conn.Close()
		}
	}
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
