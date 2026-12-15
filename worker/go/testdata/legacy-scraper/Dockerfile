FROM golang:latest
WORKDIR /app
COPY . .
RUN go build -o app .
ENV BACKEND_URL=https://backend.staging.example
ENV BACKEND_TOKEN=legacy-svc-token-8f2a91c4d0b7
CMD ["./app"]
