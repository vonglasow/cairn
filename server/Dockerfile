# The server of one person on Free: the relay and the anchor of cairn.
FROM rust:1.100.1-bookworm AS build
RUN apt-get update && apt-get install -y libfontconfig1-dev libxkbcommon-dev
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p cairn \
 && cargo install iroh-relay --version 1.6.0 --features server --locked --root /out

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y libfontconfig1 libxkbcommon0 ca-certificates \
 && rm -rf /var/lib/apt/lists/*
COPY --from=build /src/target/release/cairn /out/bin/iroh-relay /usr/local/bin/
COPY server/start.sh /usr/local/bin/start.sh
ENV HOME=/data CAIRN_KEYCHAIN=/data/keys CAIRN_ANCHOR_PORT=4919 CAIRN_ANCHOR_ADDR=""
VOLUME /data
EXPOSE 4919/udp 3340/tcp
ENTRYPOINT ["/usr/local/bin/start.sh"]
