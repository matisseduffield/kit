export PATH=$PATH:$HOME/.local/bin
[ "$VERSION" = 10l ] || timeout 60 vncdo -s 127.0.0.1::5900 key super-r pause 2 type "taskkill /f /im SystemSettings.exe" key enter pause 2
echo closed $VERSION
