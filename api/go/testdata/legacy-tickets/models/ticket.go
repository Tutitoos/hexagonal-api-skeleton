package models

import "time"

type Ticket struct {
	ID         uint       `gorm:"primaryKey" json:"id"`
	Title      string     `json:"title"`
	Body       string     `json:"body"`
	Status     string     `json:"status"` // open | closed
	Priority   int        `json:"priority"`
	CustomerID uint       `json:"customer_id"`
	AssigneeID uint       `json:"assignee_id"`
	CreatedAt  time.Time  `json:"created_at"`
	ClosedAt   *time.Time `json:"closed_at"`
	Customer   User       `gorm:"foreignKey:CustomerID" json:"customer"`
}
