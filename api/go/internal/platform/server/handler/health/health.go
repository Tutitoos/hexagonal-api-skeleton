// Package health is the only REST handler of the service.
package health

import (
	"net/http"

	"github.com/gin-gonic/gin"
)

// Handler answers GET /health.
func Handler() gin.HandlerFunc {
	return func(c *gin.Context) { c.JSON(http.StatusOK, gin.H{"status": "ok"}) }
}
