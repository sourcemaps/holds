FROM debian:bullseye-slim
# The live mirror has dropped this version. The image itself names the snapshot that it was made from.
RUN sed -i -e '/^deb /d' -e 's/^# deb /deb [check-valid-until=no] /' /etc/apt/sources.list && apt-get update -qq && apt-get install -y -qq --no-install-recommends gcc libc6-dev && rm -rf /var/lib/apt/lists/*
