FROM rgb-p10-setup:local
ADD sm83.tar.gz /opt/
COPY cargo-gb /opt/bin/cargo-gb
COPY vendor /opt/vendor
COPY config.toml /opt/config.toml
COPY game_inspection.py guest.py /opt/
USER 65534:65534
WORKDIR /work
ENTRYPOINT ["/usr/bin/env","-i","HOME=/work","TMPDIR=/work","CARGO_HOME=/work/cargo","CARGO_NET_OFFLINE=true","RUSTUP_HOME=/usr/local/rustup","PATH=/opt/rust-z80/build/x86_64-unknown-linux-gnu/stage1/bin:/opt/bin:/usr/local/cargo/bin:/usr/local/bin:/usr/bin:/bin","/usr/local/bin/python3","-I","/opt/guest.py"]
