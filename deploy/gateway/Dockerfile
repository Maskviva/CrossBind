FROM debian:bookworm-slim
WORKDIR /opt/crossbind
COPY --chmod=0555 crossbind-gateway crossbind-transport ./
USER 65532:65532
ENTRYPOINT ["/opt/crossbind/crossbind-gateway", "/opt/crossbind/server.properties"]
