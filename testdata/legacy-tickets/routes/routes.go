package routes

import (
	"github.com/acme/legacy-tickets/controllers"
	"github.com/acme/legacy-tickets/middleware"
	"github.com/gin-gonic/gin"
)

func Setup() *gin.Engine {
	r := gin.Default()
	r.GET("/health", func(c *gin.Context) { c.JSON(200, gin.H{"ok": true}) })

	api := r.Group("/api/v1")
	api.POST("/login", controllers.Login)

	authed := api.Group("/")
	authed.Use(middleware.Auth())
	authed.POST("/tickets", controllers.CreateTicket)
	authed.GET("/tickets", controllers.ListTickets)
	authed.GET("/tickets/:id", controllers.GetTicket)
	authed.PUT("/tickets/:id/close", controllers.CloseTicket)
	authed.DELETE("/tickets/:id", controllers.DeleteTicket)

	staff := authed.Group("/")
	staff.Use(middleware.RequireRole("agent", "admin"))
	staff.PUT("/tickets/:id/assign", controllers.AssignTicket)

	admin := authed.Group("/")
	admin.Use(middleware.RequireRole("admin"))
	admin.GET("/users", controllers.ListUsers)
	admin.POST("/users", controllers.CreateUser)
	return r
}
