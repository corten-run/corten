package main

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"io"
	"net"
	"net/http"
	"net/http/httptest"
	"net/url"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	"github.com/gin-gonic/gin"
)

// Give the actual source clients an observable dial, without replacing HTTP parsing.
func terminalRouter(t *testing.T, name, base string, dial func(context.Context, string, string) (net.Conn, error)) (*gin.Engine, *recordJSONClient) {
	t.Helper()
	previous := http.DefaultTransport
	transport := previous.(*http.Transport).Clone()
	transport.DialContext = dial
	http.DefaultTransport = transport
	defer func() { http.DefaultTransport = previous }()
	router, _, client := nativeSourceRouter(t, name, "api", base, nil)
	return router, client
}

type terminalSocket struct {
	net.Conn
	closed    atomic.Bool
	failWrite atomic.Bool
	writes    atomic.Int32
	mu        sync.Mutex
	wire      bytes.Buffer
	wantMore  chan struct{}
}

func (s *terminalSocket) Write(p []byte) (int, error) {
	s.writes.Add(1)
	if s.failWrite.Load() {
		return 0, io.ErrClosedPipe
	}
	return s.Conn.Write(p)
}

func (s *terminalSocket) Read(p []byte) (int, error) {
	s.mu.Lock()
	if s.wantMore != nil && bytes.Contains(s.wire.Bytes(), []byte("\r\n\r\n ")) {
		close(s.wantMore)
		s.wantMore = nil
	}
	s.mu.Unlock()
	n, err := s.Conn.Read(p)
	s.mu.Lock()
	s.wire.Write(p[:n])
	s.mu.Unlock()
	return n, err
}

func (s *terminalSocket) Close() error {
	err := s.Conn.Close()
	if err == nil {
		s.closed.Store(true)
	}
	return err
}

type terminalRecorder struct {
	*httptest.ResponseRecorder
	check func()
}

func (r terminalRecorder) WriteHeader(status int) {
	r.check()
	r.ResponseRecorder.WriteHeader(status)
}

func TestNativeJSONOwnsTerminalExchange(t *testing.T) {
	for _, record := range nativeRecords {
		for _, tc := range []struct {
			name           string
			upstream, want int
		}{
			{"typed", 200, 200}, {"missing", 404, 404}, {"unavailable", 503, 502},
			{"short-missing", 404, 502}, {"stalled-missing", 404, 504}, {"aborted-headers", 0, 502},
			{"empty-missing", 404, 404}, {"invalid-record", 200, 502}, {"upgrade", 101, 502},
		} {
			t.Run(record.name+"/"+tc.name, func(t *testing.T) {
				var calls, dials atomic.Int32
				const suffix = "end of source body"
				wantMore := make(chan struct{})
				upstream := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
					calls.Add(1)
					if r.Method != http.MethodGet || r.Proto != "HTTP/1.1" || r.URL.Path != "/"+record.name+"/records/"+record.id {
						t.Errorf("unexpected source request: %s %s %s", r.Method, r.Proto, r.URL.Path)
					}
					switch tc.name {
					case "typed":
						_ = json.NewEncoder(w).Encode(record.record())
					case "empty-missing":
						w.Header().Set("Content-Length", "0")
						w.WriteHeader(http.StatusNotFound)
					case "aborted-headers":
						conn, _, err := w.(http.Hijacker).Hijack()
						if err != nil {
							t.Error(err)
							return
						}
						_ = conn.Close()
					case "invalid-record":
						w.Header().Set("Content-Length", "100")
						_, _ = io.WriteString(w, "!")
						w.(http.Flusher).Flush()
						<-r.Context().Done()
					case "upgrade":
						w.Header().Set("Connection", "Upgrade")
						w.Header().Set("Upgrade", "test")
						w.WriteHeader(http.StatusSwitchingProtocols)
						w.(http.Flusher).Flush()
						<-r.Context().Done()
					default:
						w.Header().Set("Content-Length", fmt.Sprint(len(suffix)+1))
						w.WriteHeader(tc.upstream)
						_, _ = io.WriteString(w, " ")
						w.(http.Flusher).Flush()
						switch tc.name {
						case "short-missing":
							return
						case "stalled-missing":
							<-r.Context().Done()
						default:
							select {
							case <-wantMore:
								_, _ = io.WriteString(w, suffix)
							case <-r.Context().Done():
							}
						}
					}
				}))
				t.Cleanup(upstream.Close)
				var socket atomic.Pointer[terminalSocket]
				router, client := terminalRouter(t, record.name, upstream.URL, func(ctx context.Context, network, addr string) (net.Conn, error) {
					dials.Add(1)
					conn, err := (&net.Dialer{}).DialContext(ctx, network, addr)
					if err != nil {
						return nil, err
					}
					s := &terminalSocket{Conn: conn, wantMore: wantMore}
					socket.Store(s)
					return s, nil
				})
				client.timeout = time.Second
				reusable := tc.name == "typed" || tc.name == "missing" || tc.name == "unavailable" || tc.name == "empty-missing"
				res := terminalRecorder{httptest.NewRecorder(), func() {
					s := socket.Load()
					client.mu.Lock()
					pooled := len(client.idle) == 1
					client.mu.Unlock()
					if s == nil || s.closed.Load() == reusable || pooled != reusable {
						t.Errorf("response started without terminal source ownership: pooled=%t want reusable=%t", pooled, reusable)
					}
					if s != nil && (tc.name == "missing" || tc.name == "unavailable") {
						s.mu.Lock()
						defer s.mu.Unlock()
						if !bytes.HasSuffix(s.wire.Bytes(), []byte(suffix)) {
							t.Error("response started before the complete non-200 body was read")
						}
					}
				}}
				router.ServeHTTP(res, httptest.NewRequest(http.MethodGet, "/api/"+record.name+"/"+record.id, nil))
				nativeJSON(t, res.Result(), res.Body.Bytes(), tc.want, false)
				if tc.name == "typed" {
					nativeSameRecord(t, res.Body.Bytes(), record.record())
				}
				if calls.Load() != 1 || dials.Load() != 1 {
					t.Errorf("source GETs=%d dials=%d; want one each", calls.Load(), dials.Load())
				}
			})
		}
	}
}

func TestNativeJSONDoesNotRetryUnwrittenGET(t *testing.T) {
	var gets, dials atomic.Int32
	upstream := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) {
		gets.Add(1)
		_ = json.NewEncoder(w).Encode(sampleCatalogRecord())
	}))
	t.Cleanup(upstream.Close)
	var warm atomic.Pointer[terminalSocket]
	router, _ := terminalRouter(t, "catalog", upstream.URL, func(ctx context.Context, network, addr string) (net.Conn, error) {
		n := dials.Add(1)
		conn, err := (&net.Dialer{}).DialContext(ctx, network, addr)
		if err != nil {
			return nil, err
		}
		s := &terminalSocket{Conn: conn}
		if n == 1 {
			warm.Store(s)
		}
		return s, nil
	})
	read := func() int {
		res := httptest.NewRecorder()
		router.ServeHTTP(res, httptest.NewRequest(http.MethodGet, "/api/catalog/record_1", nil))
		return res.Code
	}
	if status := read(); status != http.StatusOK || gets.Load() != 1 || warm.Load() == nil {
		t.Fatalf("warm read: status=%d GETs=%d", status, gets.Load())
	}
	socket := warm.Load()
	writes := socket.writes.Load()
	socket.failWrite.Store(true)
	if status := read(); status != http.StatusBadGateway || gets.Load() != 1 || dials.Load() != 1 ||
		socket.writes.Load() != writes+1 || !socket.closed.Load() {
		t.Fatalf("failed send: status=%d GETs=%d dials=%d writes=%d closed=%t", status, gets.Load(), dials.Load(), socket.writes.Load()-writes, socket.closed.Load())
	}
	if status := read(); status != http.StatusOK || gets.Load() != 2 || dials.Load() != 2 {
		t.Fatalf("next independent read: status=%d GETs=%d dials=%d", status, gets.Load(), dials.Load())
	}
}

func TestNativeJSONProxyUsesRequestAuthority(t *testing.T) {
	req := httptest.NewRequest(http.MethodGet, "http://records.example.test:8080/catalog/records/record_1", nil)
	wanted := fmt.Errorf("proxy decision for exact request")
	previous := http.DefaultTransport
	transport := previous.(*http.Transport).Clone()
	transport.Proxy = func(probe *http.Request) (*url.URL, error) {
		if probe.URL.Host != req.URL.Host {
			t.Errorf("proxy authority = %q, want %q", probe.URL.Host, req.URL.Host)
		}
		return nil, wanted
	}
	http.DefaultTransport = transport
	defer func() { http.DefaultTransport = previous }()
	if _, err := newRecordJSONClient().Do(req); err != wanted {
		t.Fatalf("proxy refusal = %v, want exact decision", err)
	}
}

func TestNativeJSONCanceledDialIsTerminal(t *testing.T) {
	for _, record := range nativeRecords {
		for _, lateSocket := range []bool{false, true} {
			t.Run(fmt.Sprintf("%s/late-socket=%t", record.name, lateSocket), func(t *testing.T) {
				testCanceledRecordDial(t, record.name, record.id, lateSocket)
			})
		}
	}
}

func testCanceledRecordDial(t *testing.T, name, id string, lateSocket bool) {
	t.Helper()
	var socket *terminalSocket
	if lateSocket {
		client, peer := net.Pipe()
		t.Cleanup(func() { _ = peer.Close() })
		t.Cleanup(func() { _ = client.Close() })
		socket = &terminalSocket{Conn: client}
	}
	started, finished, release := make(chan struct{}), make(chan struct{}), make(chan struct{})
	defer close(release)
	var dials atomic.Int32
	router, _ := terminalRouter(t, name, "http://127.0.0.1:1", func(ctx context.Context, _, _ string) (net.Conn, error) {
		if dials.Add(1) == 1 {
			close(started)
			defer close(finished)
		}
		select {
		case <-ctx.Done():
			if socket != nil {
				return socket, nil
			}
			return nil, ctx.Err()
		case <-release:
			return nil, context.Canceled
		}
	})
	ctx, cancel := context.WithCancel(t.Context())
	defer cancel()
	res := terminalRecorder{httptest.NewRecorder(), func() {
		select {
		case <-finished:
		default:
			t.Error("response started before source dial finished")
		}
		if socket != nil && (!socket.closed.Load() || socket.writes.Load() != 0) {
			t.Error("the late socket was not closed without dispatch")
		}
	}}
	done := make(chan struct{})
	defer close(done)
	go func() {
		select {
		case <-started:
			cancel()
		case <-done:
		}
	}()
	router.ServeHTTP(res, httptest.NewRequest(http.MethodGet, "/api/"+name+"/"+id, nil).WithContext(ctx))
	nativeJSON(t, res.Result(), res.Body.Bytes(), http.StatusRequestTimeout, false)
	if dials.Load() != 1 {
		t.Errorf("source dials=%d want=1", dials.Load())
	}
}
