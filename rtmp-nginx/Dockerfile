FROM alpine:3.21
RUN apk add --no-cache nginx nginx-mod-rtmp && mkdir -p /tmp/rtmp && chown nginx /tmp/rtmp
COPY nginx.conf /etc/nginx/nginx.conf
EXPOSE 1935 8080
CMD ["sh", "-c", "chown nginx /tmp/rtmp && exec nginx -g 'daemon off;'"]
