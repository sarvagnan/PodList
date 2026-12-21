#!/usr/bin/env bash
# Private loopback HTTPS forwarding for qualification on a DISPOSABLE Linux machine only.
# Creates a throwaway test CA, adds it to this machine's system trust store, and runs
# Caddy on 127.0.0.1:443 forwarding https://$NAME to 127.0.0.1:$PORT with Host kept and
# X-Forwarded-Proto: https. Nothing is exposed beyond loopback.
#   qualify/https-proxy.sh start [NAME] [PORT]   (defaults podlist.qual.test 8787)
#   qualify/https-proxy.sh stop
set -euo pipefail
dir=${QUAL_DIR:-$HOME/podlist-qual-tls}
name=${2:-podlist.qual.test}
port=${3:-8787}
case "${1:-}" in
start)
  test ! -e "$dir" || { echo "$dir exists" >&2; exit 1; }
  mkdir -m 700 "$dir" && cd "$dir"
  openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 2 \
    -subj "/CN=PodList qualification test CA" -keyout ca.key -out ca.crt 2>/dev/null
  openssl req -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -subj "/CN=$name" \
    -keyout leaf.key -out leaf.csr 2>/dev/null
  printf 'subjectAltName=DNS:%s\nextendedKeyUsage=serverAuth\n' "$name" > ext
  openssl x509 -req -in leaf.csr -CA ca.crt -CAkey ca.key -CAcreateserial -days 2 \
    -extfile ext -out leaf.crt 2>/dev/null
  cat > Caddyfile <<CADDY
{
	admin off
	auto_https disable_redirects
	skip_install_trust
}
https://$name {
	bind 127.0.0.1
	tls $dir/leaf.crt $dir/leaf.key
	reverse_proxy 127.0.0.1:$port {
		flush_interval -1
	}
}
CADDY
  grep -q " $name\$" /etc/hosts || echo "127.0.0.1 $name" | sudo tee -a /etc/hosts >/dev/null
  sudo cp ca.crt /usr/local/share/ca-certificates/podlist-qual-test.crt
  sudo update-ca-certificates >/dev/null
  sudo setsid nohup caddy run --config Caddyfile --adapter caddyfile > caddy.log 2>&1 < /dev/null &
  for _ in $(seq 50); do curl -s -o /dev/null "https://$name/" && break; sleep 0.2; done
  # Chromium accepts this key through --ignore-certificate-errors-spki-list.
  openssl x509 -in leaf.crt -pubkey -noout | openssl pkey -pubin -outform der |
    openssl dgst -sha256 -binary | base64 > spki
  echo "https://$name -> 127.0.0.1:$port, SPKI $(cat spki)"
  ;;
stop)
  sudo pkill -x caddy || true
  sudo rm -f /usr/local/share/ca-certificates/podlist-qual-test.crt
  sudo update-ca-certificates --fresh >/dev/null
  sudo sed -i "/ $name\$/d" /etc/hosts
  rm -rf "$dir"
  ;;
*) echo "usage: $0 start|stop [NAME] [PORT]" >&2; exit 2 ;;
esac
