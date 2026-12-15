package services

import (
	"errors"
	"time"

	"github.com/acme/legacy-tickets/config"
	"github.com/acme/legacy-tickets/models"
)

type TicketService struct{}

func (s *TicketService) Create(title, body string, customerID uint) (*models.Ticket, error) {
	if title == "" {
		return nil, errors.New("title required")
	}
	t := &models.Ticket{Title: title, Body: body, Status: "open", Priority: 1, CustomerID: customerID, CreatedAt: time.Now()}
	if err := config.DB.Create(t).Error; err != nil {
		return nil, err
	}
	return t, nil
}

func (s *TicketService) List() ([]models.Ticket, error) {
	var ts []models.Ticket
	if err := config.DB.Find(&ts).Error; err != nil {
		return nil, err
	}
	for i := range ts {
		config.DB.First(&ts[i].Customer, ts[i].CustomerID)
	}
	return ts, nil
}

func (s *TicketService) ListByAssignee(assigneeID uint) ([]models.Ticket, error) {
	var ts []models.Ticket
	err := config.DB.Where("assignee_id = ?", assigneeID).Find(&ts).Error
	return ts, err
}

func (s *TicketService) Assign(id, assigneeID uint) (*models.Ticket, error) {
	var t models.Ticket
	if err := config.DB.First(&t, id).Error; err != nil {
		return nil, err
	}
	t.AssigneeID = assigneeID
	if time.Since(t.CreatedAt) > 48*time.Hour && t.Priority < 3 {
		t.Priority++
	}
	if err := config.DB.Save(&t).Error; err != nil {
		return nil, err
	}
	return &t, nil
}
