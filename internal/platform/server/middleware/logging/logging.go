// Package logging logs one structured line per request.
package logging

import (
	"log/slog"
	"time"

	"github.com/gin-gonic/gin"
)

// Middleware logs method, path, status and latency with slog.
func Middleware(log *slog.Logger) gin.HandlerFunc {
	return func(c *gin.Context) {
		start := time.Now()
		ctx := c.Request.Context() // captured before Next: it carries the server span for trace_id correlation
		c.Next()
		log.InfoContext(
			ctx, "http request",
			"method", c.Request.Method,
			"path", c.Request.URL.Path,
			"status", c.Writer.Status(),
			"duration", time.Since(start),
		)
	}
}
