FROM rust:1-alpine AS c5-builder

RUN apk add --no-cache musl-dev

WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates

RUN cargo build --release --locked -p c5-cli

FROM eclipse-temurin:21-jdk-alpine AS structurizr-builder

ARG STRUCTURIZR_VERSION=v2026.10.26

RUN apk add --no-cache curl tar

WORKDIR /build
RUN curl -fsSL "https://github.com/structurizr/structurizr/archive/refs/tags/${STRUCTURIZR_VERSION}.tar.gz" \
    | tar -xz --strip-components=1 \
 && ./mvnw -B -Dmaven.test.skip=true -Dapp.revision="${STRUCTURIZR_VERSION#v}" package \
 && mkdir -p /out \
 && cp structurizr-application/target/structurizr-*.war /out/structurizr.war \
 && cp -r structurizr-themes /out/structurizr-themes \
 && cp LICENSE /out/structurizr-LICENSE

FROM eclipse-temurin:21-jre-alpine

ENV PORT=8080

COPY --from=c5-builder /src/target/release/c5 /usr/local/bin/c5
COPY --from=structurizr-builder /out/structurizr.war /usr/local/structurizr.war
COPY --from=structurizr-builder /out/structurizr-themes /usr/local/structurizr-themes
COPY --from=structurizr-builder /out/structurizr-LICENSE /usr/share/licenses/structurizr/LICENSE
COPY LICENSE /usr/share/licenses/c5/LICENSE
COPY docker/entrypoint.sh /usr/local/bin/c5-entrypoint

RUN chmod +x /usr/local/bin/c5-entrypoint

EXPOSE ${PORT}

WORKDIR /usr/local/structurizr

ENTRYPOINT ["/usr/local/bin/c5-entrypoint"]
