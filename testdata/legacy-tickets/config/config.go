package config

import (
	"log"
	"os"

	"github.com/acme/legacy-tickets/models"
	"github.com/glebarez/sqlite"
	"gorm.io/gorm"
)

var DB *gorm.DB

var JWTSecret = "secret123"

var DBPath = getenv("DB_PATH", "tickets.db")

func getenv(k, def string) string {
	if v := os.Getenv(k); v != "" {
		return v
	}
	return def
}

func Init() {
	db, err := gorm.Open(sqlite.Open(DBPath), &gorm.Config{})
	if err != nil {
		log.Fatal(err)
	}
	db.AutoMigrate(&models.User{}, &models.Ticket{})
	DB = db
}
