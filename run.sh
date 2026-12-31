#!/bin/bash
# Starts Windows 10, gives it whatever comes in on the branch windows-10-jobs, and puts what was seen on windows-10-seen-$VERSION.
set -u
df -h / /mnt; ls -l /dev/kvm
sudo chmod 666 /dev/kvm
W=/mnt/w; [ "$(df --output=avail /mnt | tail -1)" -gt 45000000 ] || W=$HOME/w
sudo mkdir -p $W; sudo chown $USER $W; mkdir -p $W/storage $W/shared/in $W/shared/out $W/shared/apps
for a in Charge Clips Kit Mixer Scenes Snap Stash Swap Tidy; do curl -sSfL -o $W/shared/apps/$a.exe https://github.com/matisseduffield/${a,,}/releases/latest/download/$a.exe & done; wait
chmod -R 777 $W/shared
git config --global user.name github-actions; git config --global user.email github-actions@users.noreply.github.com
here=$PWD; url=https://x-access-token:$GH_TOKEN@github.com/$GITHUB_REPOSITORY
mkdir $W/seen $W/jobs
git -C $W/seen init -q -b windows-10-seen-$VERSION; git -C $W/jobs init -q
pushed() { cd $W/seen; date -u > when; git add -A; git commit -q -m "Seen"; git push -q -f "$url" windows-10-seen-$VERSION; }
docker run -d --name windows -e VERSION=$VERSION -e RAM_SIZE=8G -e CPU_CORES=4 -e DISK_SIZE=50G -e AUDIO=N -e ARGUMENTS="-audiodev none,id=quiet -device intel-hda -device hda-output,audiodev=quiet -device usb-audio,audiodev=quiet" -e WIDTH=1920 -e HEIGHT=1080 -p 8006:8006 -p 5900:5900 --device=/dev/kvm --device=/dev/net/tun --cap-add NET_ADMIN -v $W/storage:/storage -v $W/shared:/shared -v $here/oem:/oem docker.io/dockurr/windows
pipx install vncdotool >/dev/null 2>&1; export PATH=$PATH:$HOME/.local/bin
last=none; beat=0; end=$((SECONDS + 19800))
while [ $SECONDS -lt $end ]; do
  cd $W/jobs; now=none; git fetch -q --depth 1 "$url" windows-10-jobs 2>/dev/null && now=$(git rev-parse FETCH_HEAD)
  if [ $now != none ] && [ $now != $last ]; then
    git checkout -q -f FETCH_HEAD; last=$now; s=${now:0:8}
    [ -f stop ] && break
    if [ -f host.sh ]; then mkdir -p $W/seen/$s-host; cp -r . $W/host; (cd $W/host && W=$W timeout 120 bash host.sh > $W/seen/$s-host/said.txt 2>&1); rm -rf $W/host; pushed; cd $W/jobs; [ -f job.ps1 ] || continue; fi
    mkdir -p $W/shared/in/$s; cp -r * $W/shared/in/$s/; chmod -R 777 $W/shared/in; touch $W/shared/in/$s.go
  fi
  for d in $W/shared/out/*.done; do
    [ -e "$d" ] || continue; n=$(basename $d .done); [ -e $W/seen/$n ] && continue
    cp -r $W/shared/out/$n $W/seen/$n; pushed
  done
  [ -d $W/shared/so-far ] && { rm -rf $W/seen/so-far; cp -r $W/shared/so-far $W/seen/; }
  if [ $SECONDS -gt $beat ]; then
    beat=$((SECONDS + 60)); timeout 20 vncdo -s 127.0.0.1::5900 capture $W/seen/now.png >/dev/null 2>&1
    docker logs --tail 30 windows > $W/seen/container.txt 2>&1; ls $W/shared/out > $W/seen/out.txt; tail -3 $W/shared/alive.txt >> $W/seen/out.txt 2>/dev/null; docker top windows | grep -c qemu >> $W/seen/out.txt; free -m >> $W/seen/out.txt; (echo info status; sleep 1) | docker exec -i windows nc -U -q1 /run/shm/monitor.sock 2>&1 | tr -d '\r' | grep -a status: >> $W/seen/out.txt; docker exec windows sh -c 'ps aux | grep [q]emu-system | cut -c1-3000' > $W/seen/qemu.txt 2>&1; df -h $W >> $W/seen/out.txt; pushed
  fi
  sleep 5
done
docker stop -t 5 windows
