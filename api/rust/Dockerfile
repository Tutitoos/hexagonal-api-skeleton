FROM rust:1.100-slim AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY crates ./crates
RUN cargo build --release -p api --bin api --locked

FROM gcr.io/distroless/cc-debian12:nonroot
WORKDIR /app
COPY --from=build /src/target/release/api /app/api
COPY sql ./sql
EXPOSE 8080
CMD ["/app/api"]
