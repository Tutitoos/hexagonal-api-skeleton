package controllers

import (
	"net/http"
	"time"

	"github.com/acme/legacy-tickets/config"
	"github.com/acme/legacy-tickets/models"
	"github.com/gin-gonic/gin"
	"github.com/golang-jwt/jwt/v5"
)

func Login(c *gin.Context) {
	var in struct {
		Email    string `json:"email"`
		Password string `json:"password"`
	}
	if err := c.ShouldBindJSON(&in); err != nil {
		c.JSON(http.StatusBadRequest, gin.H{"error": err.Error()})
		return
	}
	var u models.User
	if err := config.DB.Where("email = ? AND password = ?", in.Email, in.Password).First(&u).Error; err != nil {
		c.JSON(http.StatusUnauthorized, gin.H{"error": "bad credentials"})
		return
	}
	tok := jwt.NewWithClaims(jwt.SigningMethodHS256, jwt.MapClaims{"user_id": u.ID, "role": u.Role})
	s, _ := tok.SignedString([]byte(config.JWTSecret))
	c.JSON(http.StatusOK, gin.H{"token": s, "issued": time.Now()})
}

func ListUsers(c *gin.Context) {
	var us []models.User
	config.DB.Find(&us)
	c.JSON(http.StatusOK, us)
}

func CreateUser(c *gin.Context) {
	var u models.User
	if err := c.ShouldBindJSON(&u); err != nil {
		c.JSON(http.StatusBadRequest, gin.H{"error": err.Error()})
		return
	}
	if err := config.DB.Create(&u).Error; err != nil {
		c.JSON(http.StatusInternalServerError, gin.H{"error": err.Error()})
		return
	}
	c.JSON(http.StatusCreated, u)
}
