# syntax=docker/dockerfile:1
FROM docker.io/library/rust:1.101.0-bookworm@sha256:2c873f08f668851095c2df73442a1a3097ba696d5a3ad46b05b52b69cf6b2e19 AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY web ./web
RUN cargo build --locked --release --bin classroom-core \
    && install -d -o 65532 -g 65532 -m 0750 /data \
    && install -o 65532 -g 65532 -m 0640 /dev/null /data/.keep

FROM gcr.io/distroless/cc-debian12:nonroot@sha256:9dac0a79194e45a7da0158a9c6da57b217585af0786db3845d1f0ec1a0dd182f
LABEL org.opencontainers.image.title="Classroom" \
      org.opencontainers.image.description="Persian-first, self-hosted classroom prototype" \
      org.opencontainers.image.source="https://github.com/cnafateh/classroom" \
      org.opencontainers.image.licenses="Apache-2.0"
COPY --from=build /src/target/release/classroom-core /usr/local/bin/classroom
COPY --from=build --chown=65532:65532 /data/ /data/
COPY LICENSE /usr/share/licenses/classroom/LICENSE
ENV CLASSROOM_BIND=0.0.0.0:3100 CLASSROOM_DB=/data/classroom.db
COPY web/fonts/OFL.txt /usr/share/licenses/classroom/Vazirmatn-OFL.txt
COPY web/vendor/LiveKit-LICENSE.txt /usr/share/licenses/classroom/LiveKit-LICENSE.txt
USER 65532:65532
WORKDIR /data
EXPOSE 3100/tcp
ENTRYPOINT ["/usr/local/bin/classroom"]
CMD ["serve"]
