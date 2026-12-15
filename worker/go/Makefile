.PHONY: fmt lint test build run

fmt:
	gofmt -l -w .

lint: ## includes the depguard dependency-direction rules
	golangci-lint run ./...

test:
	go test -race ./...

build:
	go build -o bin/workerd ./cmd/workerd

run: ## needs a reachable backend: BACKEND_URL and BACKEND_SERVICE_TOKEN (see .env.example)
	go run ./cmd/workerd
