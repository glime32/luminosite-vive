#!/bin/sh
# Installe luminosite-vive (root) : touche luminosité tenue = pas de 15 % au lieu de 5 %,
# et 1 % par appui sous 5 %.
#   pkexec sh installer.sh            installer / mettre à jour
#   pkexec sh installer.sh --retirer  arrêter et désinstaller
# Le binaire doit être compilé avant : cargo build --release
set -u
[ "$(id -u)" = 0 ] || { echo "à lancer avec pkexec"; exit 1; }
UNIT=/etc/systemd/system/luminosite-vive.service

if [ "${1:-}" = "--retirer" ]; then
    systemctl disable --now luminosite-vive.service 2>/dev/null
    rm -f "$UNIT" /usr/local/bin/luminosite-vive
    systemctl daemon-reload
    echo "luminosite-vive retiré : la touche refait 5 % par appui."
    exit 0
fi

src="$(dirname "$(readlink -f "$0")")/target/release/luminosite-vive"
[ -x "$src" ] || { echo "binaire introuvable : $src"; exit 1; }
install -m755 "$src" /usr/local/bin/luminosite-vive

cat > "$UNIT" <<'EOF'
[Unit]
Description=Touche luminosité tenue : pas plus grands

[Service]
ExecStart=/usr/local/bin/luminosite-vive 3
Restart=on-failure
RestartSec=3

[Install]
WantedBy=multi-user.target
EOF

systemctl daemon-reload
systemctl enable luminosite-vive.service
systemctl restart luminosite-vive.service
sleep 1
if systemctl is-active -q luminosite-vive.service; then
    echo "luminosite-vive actif. Tenue : pas de 15 %. Sous 5 % : 1 % par appui."
else
    journalctl -u luminosite-vive.service -n 5 --no-pager
    systemctl disable --now luminosite-vive.service
    echo "Échec : retiré, la touche marche comme avant."
fi
