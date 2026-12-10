# RTMP test sink

Local nginx-rtmp ingest for testing stream data recording without a real
streaming platform. OBS connects to it as a custom server, goes live, and the
tracker's stream session flow can be verified end to end.

## Run

```sh
docker build -t stream-tracker-rtmp rtmp-nginx
docker run -d --name stream-tracker-rtmp -p 1935:1935 -p 8188:8080 \
  -v "$PWD/rtmp-nginx/recordings:/tmp/rtmp" stream-tracker-rtmp
```

Stop and clean up:

```sh
docker stop stream-tracker-rtmp
docker rm stream-tracker-rtmp
```

## Point OBS at it

Settings → Stream → Service: Custom…, server `rtmp://127.0.0.1/live`, stream
key `test` → Start Streaming.

## Verify

- `curl http://127.0.0.1:8188/stat` — XML with the live stream, client and
  bandwidth numbers while OBS is streaming.
- `rtmp-nginx/recordings/` — one FLV per stream session, created **the moment
  the stream starts** and growing while it is live; final file after stop.
- Stand-in pusher without OBS: `ffmpeg -re -f lavfi -i testsrc=size=640x360:rate=30 -c:v libx264 -f flv rtmp://127.0.0.1/live/test`.
