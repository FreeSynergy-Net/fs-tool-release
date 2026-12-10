# Provider reinstall (way C)

Workflow: `workflows/provider-reinstall.yaml`. Tool: `scripts/installimage-config` (Python 3, ohne KI, ohne Netz).
Self test: `scripts/test_installimage_config.sh`.

## Monday procedure (Hetzner)

Nothing is deleted before the `install` step. Steps 1 to 4 only change local files. No agent has access to the server; you run everything.

1. Write `server.vars` (KEY=VALUE, no secrets), see the keys above. The exact `IMAGE` file name is only known inside the rescue system.
2. Inventory on the running system (`fs-server-run`, `fs-server-stock`), bring `bestand-vorher.json` back.
3. Generate: `scripts/installimage-config --vars server.vars --bestand bestand-vorher.json --out installimage.conf`; `--plan > plan.txt`; read the plan.
4. Check: `--check installimage.conf ...` must print `CHECK OK`.
5. Gate DATA WILL BE DELETED: repeat the host name with `--confirm-hostname`; only `GATE OK` continues.
6. Robot: Rescue tab, activate Rescue (Linux 64 bit, your public key); Reset tab, hardware reset; wait; `ssh root@<IP>`.
7. `scp installimage.conf root@<IP>:/root/`; check that `IMAGE` matches a file in the images directory.
8. Run `installimage` with the file under `fs-server-run` (call line: read `installimage -h`, [nicht belegt]). This deletes the disks.
9. Type `reboot` in the rescue system. If the server does not return: Robot reset, vKVM or rescue again (help, never a precondition).
10. Read-only check on the new system (`bestand-nachher.json`).
11. Data part from `plan.txt` (btrfs RAID1 on the free rest of both disks), mount at `/srv/freesynergy`.
12. Hand over to `server-setup` (way A). 13. Hand back the log and the files listed above.

## Evidence