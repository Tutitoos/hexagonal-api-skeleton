// Package authn authenticates the request and stores the Principal in the context.
// It only authenticates. Authorization decisions belong to the application handlers.
package authn

import (
	"log/slog"
	"net/http"
	"strings"

	"github.com/gin-gonic/gin"

	"github.com/example/hexagonal-api-skeleton/kit/auth"
)

// TokenVerifier turns a bearer token into a Principal.
type TokenVerifier interface {
	Verify(token string) (auth.Principal, error)
}

// Middleware reads `Authorization: Bearer <jwt>`.
//   - no header: the request continues anonymous; handlers answer UNAUTHENTICATED where identity is required.
//   - invalid or expired token: 401 right away, so clients know to refresh it.
//   - valid token: the Principal goes into the request context.
func Middleware(v TokenVerifier, log *slog.Logger) gin.HandlerFunc {
	return func(c *gin.Context) {
		header := c.GetHeader("Authorization")
		if header == "" {
			c.Next()
			return
		}
		token, ok := strings.CutPrefix(header, "Bearer ")
		if !ok || token == "" {
			reject(c)
			return
		}
		principal, err := v.Verify(token)
		if err != nil {
			log.WarnContext(c.Request.Context(), "token rejected", "error", err)
			reject(c)
			return
		}
		c.Request = c.Request.WithContext(auth.WithPrincipal(c.Request.Context(), principal))
		c.Next()
	}
}

func reject(c *gin.Context) {
	c.Header("WWW-Authenticate", `Bearer error="invalid_token"`)
	c.AbortWithStatusJSON(http.StatusUnauthorized, gin.H{
		"errors": []gin.H{{"message": "unauthenticated", "extensions": gin.H{"code": "UNAUTHENTICATED"}}},
	})
}
