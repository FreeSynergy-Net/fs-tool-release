# shellcheck shell=bash
# Fragment for container.sh (not run alone): the commands inside the container (the prelude of container-probe.sh did `dnf install freesynergy-release`); /rpms = the two RPM + gate/
ok() { [ "$1" = 0 ] && echo "CASE $2 ok" || echo "CASE $2 FAILED rc=$1"; }
dnf install -y createrepo_c 2>&1 | tail -2
echo '=== local install of both RPM'; dnf install -y /rpms/fs-probe-*.rpm /rpms/fs-frontend-probe-board-*.rpm 2>&1 | tail -15
rpm -q fs-probe fs-frontend-probe-board; ok $? local-install
dnf remove -y fs-probe fs-frontend-probe-board 2>&1 | tail -2
mkdir /repo && cp /rpms/*.rpm /repo/ && createrepo_c /repo >/dev/null && printf '[probe]\nname=probe\nbaseurl=file:///repo\nenabled=1\ngpgcheck=0\n' > /etc/yum.repos.d/probe.repo
echo '=== weak deps ON (default): dnf install fs-probe'; dnf install -y fs-probe 2>&1 | tail -12
rpm -q fs-probe fs-frontend-probe-board; ok $? weak-on
echo '=== fs-starter from the channel, program installed with its frontend'; rpm -q fs-starter; timeout 30 fs-starter --program probe > /tmp/st.txt 2>&1; echo "starter rc=$? (no display in the container: the window fails, the reading of the package is what counts)"; head -20 /tmp/st.txt
grep -q 'frontends board (opens: board, layout forms/board.toml)' /tmp/st.txt; ok $? starter-layout
echo '=== command fs-<name> (every program package ships it as a link to fs-starter; never --program by hand)'
[ "$(readlink /usr/bin/fs-probe)" = fs-starter ]; ok $? command-link
command -v fs-probe >/dev/null; ok $? command-in-path
timeout 30 fs-probe > /tmp/cmd.txt 2>&1; grep -q 'frontends board (opens: board, layout forms/board.toml)' /tmp/cmd.txt; ok $? command-starts
dnf remove -y fs-probe fs-frontend-probe-board 2>&1 | tail -2
echo '=== weak deps OFF'; dnf install -y --setopt=install_weak_deps=False fs-probe 2>&1 | tail -12
rpm -q fs-probe && ! rpm -q fs-frontend-probe-board; ok $? weak-off
echo '=== repoquery'; dnf repoquery -y --whatprovides 'fs-frontend(probe)' 2>&1 | tee /tmp/wp.txt
grep -q '^fs-frontend-probe-board-0:0.1.1-1' /tmp/wp.txt; ok $? whatprovides
echo '=== fs-starter in the channel'; dnf repoquery -y fs-starter 2>&1 | tail -5
echo '=== createrepo gate (createrepo_rs 0.1.9 built here)'
dnf install -y cargo gcc libxml2 xz zstd diffutils openssl-devel pkgconf 2>&1 | tail -2
cargo install createrepo_rs --version =0.1.9 --locked --root /tmp/crs 2>&1 | tail -3
PATH=/tmp/crs/bin:$PATH bash /rpms/gate/gate-createrepo.sh /repo; ok $? gate
