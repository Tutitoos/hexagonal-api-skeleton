package controllers

import (
	"net/http"

	"github.com/acme/legacy-tickets/config"
	"github.com/acme/legacy-tickets/models"
	"github.com/acme/legacy-tickets/services"
	"github.com/acme/legacy-tickets/utils"
	"github.com/gin-gonic/gin"
)

var svc = &services.TicketService{}

func CreateTicket(c *gin.Context) {
	var in struct {
		Title string `json:"title"`
		Body  string `json:"body"`
	}
	if err := c.ShouldBindJSON(&in); err != nil {
		c.JSON(http.StatusBadRequest, gin.H{"error": err.Error()})
		return
	}
	t, err := svc.Create(in.Title, in.Body, c.GetUint("user_id"))
	if err != nil {
		c.JSON(http.StatusInternalServerError, gin.H{"error": err.Error()})
		return
	}
	c.JSON(http.StatusCreated, t)
}

func ListTickets(c *gin.Context) {
	ts, err := svc.List()
	if err != nil {
		c.JSON(http.StatusInternalServerError, gin.H{"error": err.Error()})
		return
	}
	c.JSON(http.StatusOK, ts)
}

func GetTicket(c *gin.Context) {
	var t models.Ticket
	if err := config.DB.Preload("Customer").First(&t, utils.ParseID(c.Param("id"))).Error; err != nil {
		c.JSON(http.StatusNotFound, gin.H{"error": err.Error()})
		return
	}
	c.JSON(http.StatusOK, t)
}

func AssignTicket(c *gin.Context) {
	var in struct {
		AssigneeID uint `json:"assignee_id"`
	}
	if err := c.ShouldBindJSON(&in); err != nil {
		c.JSON(http.StatusBadRequest, gin.H{"error": err.Error()})
		return
	}
	t, err := svc.Assign(utils.ParseID(c.Param("id")), in.AssigneeID)
	if err != nil {
		c.JSON(http.StatusInternalServerError, gin.H{"error": err.Error()})
		return
	}
	c.JSON(http.StatusOK, t)
}

func CloseTicket(c *gin.Context) {
	var t models.Ticket
	if err := config.DB.First(&t, utils.ParseID(c.Param("id"))).Error; err != nil {
		c.JSON(http.StatusNotFound, gin.H{"error": err.Error()})
		return
	}
	if t.Priority >= 3 && c.GetString("role") == "customer" {
		c.JSON(http.StatusForbidden, gin.H{"error": "high priority tickets are closed by agents"})
		return
	}
	now := utils.Now()
	t.Status = "closed"
	t.ClosedAt = &now
	config.DB.Save(&t)
	c.JSON(http.StatusOK, t)
}

func DeleteTicket(c *gin.Context) {
	config.DB.Delete(&models.Ticket{}, utils.ParseID(c.Param("id")))
	c.Status(http.StatusNoContent)
}
