image_dir := home_directory() / ".local/share/libvirt/images"
base := image_dir / "resolute-server-cloudimg-arm64.img"
overlay := image_dir / "walgit.qcow2"
disk_size := "40G"
walgit_vars := "~/.local/share/libvirt/images/walgit-vars.fd"

default:
    @just --list

# Create the qcow2 overlay backed by the cloud image
overlay:
    qemu-img create -f qcow2 -b '{{base}}' -F qcow2 '{{overlay}}' {{disk_size}}
    qemu-img info --backing-chain '{{overlay}}'

# Throw away the overlay and make a fresh one (next boot is a first boot again)
[confirm("Delete the overlay and all guest state?")]
reset-overlay:
    rm -f '{{overlay}}'
    just overlay

# Set up private variable firmware store
firmware_vars:
    cp /opt/homebrew/share/qemu/edk2-arm-vars.fd {{walgit_vars}}

boot:
    just overlay
    @test ! -e '{{walgit_vars}}' || { echo "Setting up firmware store..."; just firmware_vars; }
    just build-machine

[working-directory(image_dir)]
build-machine:
    qemu-system-aarch64 \
          -accel hvf -machine virt -cpu host -smp 4 -m 8G \
          -drive if=pflash,format=raw,readonly=on,file=/opt/homebrew/share/qemu/edk2-aarch64-code.fd \
          -drive if=pflash,format=raw,file=walgit-vars.fd \
          -drive if=virtio,format=qcow2,file=walgit.qcow2 \
          -drive if=virtio,format=raw,readonly=on,file=walgit-seed.iso \
          -netdev user,id=net0,hostfwd=tcp:127.0.0.1:2222-:22 \
          -device virtio-net-pci,netdev=net0 \
          -nographic

login:
    ssh -p 2222 timothysmith@127.0.0.1

