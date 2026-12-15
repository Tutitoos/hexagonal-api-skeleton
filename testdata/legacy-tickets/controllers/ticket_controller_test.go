package controllers_test

import (
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"

	"github.com/acme/legacy-tickets/config"
	"github.com/acme/legacy-tickets/models"
	"github.com/acme/legacy-tickets/routes"
)

func TestCreateAndListTickets(t *testing.T) {
	config.DBPath = "file::memory:?cache=shared"
	config.Init()
	config.DB.Create(&models.User{Email: "c@x.io", Name: "Cris", Role: "customer", Password: "pw"})
	r := routes.Setup()

	login := httptest.NewRecorder()
	r.ServeHTTP(login, httptest.NewRequest(http.MethodPost, "/api/v1/login", strings.NewReader(`{"email":"c@x.io","password":"pw"}`)))
	if login.Code != 200 {
		t.Fatalf("login: %d %s", login.Code, login.Body)
	}
	tok := strings.Split(strings.Split(login.Body.String(), `"token":"`)[1], `"`)[0]

	create := httptest.NewRequest(http.MethodPost, "/api/v1/tickets", strings.NewReader(`{"title":"printer","body":"broken"}`))
	create.Header.Set("Authorization", "Bearer "+tok)
	rec := httptest.NewRecorder()
	r.ServeHTTP(rec, create)
	if rec.Code != http.StatusCreated {
		t.Fatalf("create: %d %s", rec.Code, rec.Body)
	}

	list := httptest.NewRequest(http.MethodGet, "/api/v1/tickets", nil)
	list.Header.Set("Authorization", "Bearer "+tok)
	rec = httptest.NewRecorder()
	r.ServeHTTP(rec, list)
	if rec.Code != 200 || !strings.Contains(rec.Body.String(), "printer") {
		t.Fatalf("list: %d %s", rec.Code, rec.Body)
	}
}
