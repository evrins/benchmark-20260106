FROM rust:1.100.1-slim AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release

FROM debian:bookworm-slim
COPY --from=build /src/target/release/ben-actix-web /server
ENV PORT=8080
EXPOSE 8080
ENTRYPOINT ["/server"]
