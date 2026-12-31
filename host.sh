export PATH=$PATH:$HOME/.local/bin
[ "$VERSION" = 10l ] || timeout 20 vncdo -s 127.0.0.1::5900 move 825 49 pause 0.2 click 1 pause 1 move 865 81 pause 0.2 click 1
echo closed $VERSION
