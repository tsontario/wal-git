image_dir := home_directory() / ".local/share/libvirt/images"
base := image_dir / "resolute-server-cloudimg-arm64.img"
overlay := image_dir / "walgit.qcow2"
seed := image_dir / "walgit-seed.iso"
firmware_vars := image_dir / "walgit-vars.fd"
firmware_code := "/opt/homebrew/share/qemu/edk2-aarch64-code.fd"
firmware_vars_template := "/opt/homebrew/share/qemu/edk2-arm-vars.fd"
disk_size := "40G"
ssh_port := "2222"

default:
    @just --list

# One-time setup: create the overlay and firmware vars if missing, and rebuild the seed ISO
create: overlay firmware-vars seed

# Create the qcow2 overlay backed by the cloud image; keeps an existing one
overlay:
    #!/bin/sh
    set -eu
    if [ -e '{{overlay}}' ]; then
        echo "Keeping existing {{overlay}}"
    else
        qemu-img create -f qcow2 -b '{{base}}' -F qcow2 '{{overlay}}' {{disk_size}}
        qemu-img info --backing-chain '{{overlay}}'
    fi

# Create the private firmware variable store; keeps an existing one
firmware-vars:
    #!/bin/sh
    set -eu
    if [ -e '{{firmware_vars}}' ]; then
        echo "Keeping existing {{firmware_vars}}"
    else
        cp '{{firmware_vars_template}}' '{{firmware_vars}}'
    fi

# Rebuild the cloud-init seed ISO from vm/user-data and vm/meta-data
seed:
    mkisofs -quiet -output '{{seed}}' -volid cidata -joliet -rock vm/user-data vm/meta-data

# Start the VM with its serial console in this terminal (Ctrl-A X kills it)
boot:
    @for f in '{{base}}' '{{overlay}}' '{{firmware_vars}}' '{{seed}}'; do test -e "$f" || { echo "missing $f; run 'just create'" >&2; exit 1; }; done
    qemu-system-aarch64 \
        -accel hvf -machine virt -cpu host -smp 4 -m 8G \
        -drive 'if=pflash,format=raw,readonly=on,file={{firmware_code}}' \
        -drive 'if=pflash,format=raw,file={{firmware_vars}}' \
        -drive 'if=virtio,format=qcow2,file={{overlay}}' \
        -drive 'if=virtio,format=raw,readonly=on,file={{seed}}' \
        -netdev 'user,id=net0,hostfwd=tcp:127.0.0.1:{{ssh_port}}-:22' \
        -device virtio-net-pci,netdev=net0 \
        -nographic

# SSH into the running VM
login:
    ssh -p {{ssh_port}} timothysmith@127.0.0.1

# Throw away the guest disk and firmware vars and recreate them (next boot is a first boot again)
[confirm("Delete the overlay, the firmware vars and all guest state?")]
reset: && overlay firmware-vars
    rm -f '{{overlay}}' '{{firmware_vars}}'
    -ssh-keygen -R '[127.0.0.1]:{{ssh_port}}'
