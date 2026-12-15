package main

import (
	"fmt"
	"log"

	"github.com/acme/legacy-tickets/config"
	"github.com/acme/legacy-tickets/routes"
)

func main() {
	config.Init()
	r := routes.Setup()
	fmt.Println("listening on :8080")
	log.Fatal(r.Run(":8080"))
}
