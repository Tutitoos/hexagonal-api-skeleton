package models

type User struct {
	ID       uint   `gorm:"primaryKey" json:"id"`
	Email    string `gorm:"uniqueIndex" json:"email"`
	Name     string `json:"name"`
	Role     string `json:"role"` // admin | agent | customer
	Password string `json:"password"`
}
