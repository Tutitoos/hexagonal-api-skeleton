// Package recovery turns panics into 500 responses.
package recovery

import (
	"log/slog"
	"net/http"

	"github.com/gin-gonic/gin"
)

// Middleware recovers from panics, logs them and answers 500 without details.
func Middleware(log *slog.Logger) gin.HandlerFunc {
	return func(c *gin.Context) {
		defer func() {
			if p := recover(); p != nil {
				log.ErrorContext(c.Request.Context(), "panic recovered", "panic", p)
				c.AbortWithStatus(http.StatusInternalServerError)
			}
		}()
		c.Next()
	}
}
