FROM rust:1.100.1-bookworm@sha256:e8e9a26557403bec5a37ba8b0c3f57ec0992f984ade7dee820071ab418a86b85 AS rust
RUN rustup component add rustfmt clippy \
    && echo "968fcc31a8b74d7305ef2414830a57a3741405631c8db99f40f9aadcfcf6b4b6  $(rustup which rustfmt)" | sha256sum -c - \
    && echo "36d53a4245f11f5d126d86e61348bf2caec72d251161025d66b28d272aec4c0d  $(rustup which clippy-driver)" | sha256sum -c -
FROM python:3.13-slim-bookworm@sha256:f0fa218d5b06f9b9235024fa061cde2cb141f726de52134471053d2d9b5324a3 AS host
RUN apt-get update -qq && apt-get install -y --no-install-recommends build-essential jq ca-certificates \
    && test "$(dpkg-query -W | LC_ALL=C sort | sha256sum | cut -d' ' -f1)" = "120caf0227bb3f1a22b15c73218a05fea6459f04dce0efaa24e0f3ae99eb5e9e" \
    && rm -rf /var/lib/apt/lists/*
COPY --from=rust /usr/local/rustup /usr/local/rustup
COPY --from=rust /usr/local/cargo/bin /usr/local/cargo/bin
ENV RUSTUP_HOME=/usr/local/rustup PATH=/usr/local/cargo/bin:$PATH \
    CARGO_HOME=/tmp/cargo CARGO_TARGET_DIR=/tmp/target HOME=/tmp
COPY tools/pocket/contract-requirements.txt /tmp/contracts.txt
RUN python -m pip install --no-cache-dir --require-hashes --only-binary=:all: -r /tmp/contracts.txt \
    && rustc -V && cargo -V && cargo fmt --version && cargo clippy -V
WORKDIR /rgb

# The host verifier never needs access to the compiler checkout or its cache.
FROM rust AS target
RUN apt-get update -qq && apt-get install -y --no-install-recommends \
    cmake ninja-build jq python3 libdigest-sha-perl clang libssl-dev pkg-config \
    && test "$(dpkg-query -W | LC_ALL=C sort | sha256sum | cut -d' ' -f1)" = "d24697862122bf120deaeee46554bf681d2a3aaccbc42bd64e9473a3fe1939d4" \
    && rm -rf /var/lib/apt/lists/*
# Docker copies these permissions into the anonymous compiler build volume.
RUN mkdir /bootstrap && chmod 1777 /bootstrap
ENV HOME=/tmp CARGO_HOME=/tools/cargo CARGO_TARGET_DIR=/tmp/target
WORKDIR /rgb
