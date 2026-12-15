// Package server is the Gin HTTP transport: /graphql, /health, optional /mcp and (local only) /playground.
package server

import (
	"context"
	"errors"
	"log/slog"
	"net"
	"net/http"
	"strconv"
	"time"

	"github.com/99designs/gqlgen/graphql/playground"
	"github.com/gin-gonic/gin"
	"go.opentelemetry.io/contrib/instrumentation/github.com/gin-gonic/gin/otelgin"

	"github.com/example/hexagonal-api-skeleton/internal/platform/server/handler/health"
	"github.com/example/hexagonal-api-skeleton/internal/platform/server/middleware/authn"
	"github.com/example/hexagonal-api-skeleton/internal/platform/server/middleware/logging"
	"github.com/example/hexagonal-api-skeleton/internal/platform/server/middleware/recovery"
	"github.com/example/hexagonal-api-skeleton/internal/platform/telemetry"
)

// maxBodyBytes caps GraphQL request bodies.
const maxBodyBytes = 1 << 20

// Config configures the HTTP server.
type Config struct {
	Host            string
	Port            uint
	ShutdownTimeout time.Duration
	Local           bool // enables the playground and gin debug mode
}

// Server is the HTTP server.
type Server struct {
	cfg    Config
	engine *gin.Engine
	log    *slog.Logger
}

// New builds a Server serving the given GraphQL handler. Requests with a bearer token are authenticated by verifier.
// Middleware order matters: tracing wraps everything so the server span covers recovery, logging and auth,
// and logs written inside carry the trace id.
func New(cfg Config, graphqlHandler http.Handler, verifier authn.TokenVerifier, tel telemetry.Telemetry, log *slog.Logger) *Server {
	if cfg.Local {
		gin.SetMode(gin.DebugMode)
	} else {
		gin.SetMode(gin.ReleaseMode)
	}

	s := &Server{cfg: cfg, engine: gin.New(), log: log}
	s.engine.Use(
		otelgin.Middleware(
			tel.ServiceName,
			otelgin.WithTracerProvider(tel.TracerProvider),
			otelgin.WithMeterProvider(tel.MeterProvider),
			otelgin.WithPropagators(tel.Propagator),
			otelgin.WithFilter(func(r *http.Request) bool { return r.URL.Path != "/health" }), // probes would drown real traces
		),
		recovery.Middleware(log), logging.Middleware(log), authn.Middleware(verifier, log),
	)

	s.engine.GET("/health", health.Handler())
	s.engine.POST("/graphql", func(c *gin.Context) {
		c.Request.Body = http.MaxBytesReader(c.Writer, c.Request.Body, maxBodyBytes)
		graphqlHandler.ServeHTTP(c.Writer, c.Request)
	})
	if cfg.Local {
		s.engine.GET("/playground", gin.WrapH(playground.Handler("GraphQL", "/graphql")))
	}
	return s
}

// MountMCP serves an MCP handler at /mcp behind the same middleware as /graphql (tracing, JWT authentication).
// Call it only when MCP is enabled: without it /mcp is a plain 404.
func (s *Server) MountMCP(h http.Handler) {
	s.engine.Any("/mcp", func(c *gin.Context) {
		c.Request.Body = http.MaxBytesReader(c.Writer, c.Request.Body, maxBodyBytes)
		h.ServeHTTP(c.Writer, c.Request)
	})
}

// Handler returns the underlying http.Handler (used by tests).
func (s *Server) Handler() http.Handler { return s.engine }

// Run serves until ctx is cancelled, then shuts down gracefully.
func (s *Server) Run(ctx context.Context) error {
	srv := &http.Server{
		Addr:              net.JoinHostPort(s.cfg.Host, strconv.FormatUint(uint64(s.cfg.Port), 10)),
		Handler:           s.engine,
		ReadHeaderTimeout: 5 * time.Second,
	}

	errCh := make(chan error, 1)
	go func() {
		s.log.Info("server listening", "addr", srv.Addr)
		if err := srv.ListenAndServe(); err != nil && !errors.Is(err, http.ErrServerClosed) {
			errCh <- err
		}
		close(errCh)
	}()

	select {
	case err := <-errCh:
		return err
	case <-ctx.Done():
	}

	shutdownCtx, cancel := context.WithTimeout(context.Background(), s.cfg.ShutdownTimeout)
	defer cancel()
	return srv.Shutdown(shutdownCtx)
}
