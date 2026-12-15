.PHONY: generate fmt lint test test-short build run up down token specs observe

generate: ## gqlgen + mockery; CI fails if this leaves a diff
	go generate ./...

fmt:
	gofmt -l -w .

lint: ## includes the depguard architecture rules
	golangci-lint run ./...

test: ## needs Docker (testcontainers)
	go test -race ./...

test-short: ## skips the Docker integration tests
	go test -race -short ./...

build:
	go build -o bin/api ./cmd/api

run: ## local dev: starts postgres and the api with migrations applied on boot
	docker compose up --build

up:
	docker compose up -d postgres

down:
	docker compose down -v

specs: ## validate openspec specs and active changes (needs node)
	npx -y @fission-ai/openspec@latest validate --all --strict --no-interactive

observe: ## postgres + otel collector; then run the API with APP_OTELENABLED=true OTEL_EXPORTER_OTLP_ENDPOINT=http://localhost:4317
	docker compose --profile observability up -d postgres otel-collector

token: ## dev JWT: make token SUB=<uuid> ROLES=admin,author
	@go run ./cmd/devtoken -sub "$(SUB)" -roles "$(ROLES)"
