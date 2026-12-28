{ pkgs, self }:

let
  interpreter =
    if pkgs.stdenv.hostPlatform.isAarch64 then
      "/lib/ld-linux-aarch64.so.1"
    else
      "/lib64/ld-linux-x86-64.so.2";

  foreignHello = pkgs.runCommandCC "foreign-hello" { nativeBuildInputs = [ pkgs.patchelf ]; } ''
    cat > hello.c <<'EOF'
    #include <stdio.h>
    int main(void) { puts("foreign hello"); return 0; }
    EOF
    $CC hello.c -o hello
    patchelf --set-interpreter ${interpreter} --remove-rpath hello
    install -Dm755 hello $out/bin/foreign-hello
  '';
in
pkgs.testers.nixosTest {
  name = "vorpal";

  nodes.machine = {
    imports = [ self.nixosModules.default ];

    services.vorpal = {
      enable = true;
      user = "alice";
    };

    users.users.alice.isNormalUser = true;
  };

  testScript = ''
    machine.wait_for_unit("vorpal.service")
    machine.wait_for_file("/var/lib/vorpal/vorpal.sock")
    machine.succeed("test -S /var/lib/vorpal/vorpal.sock")
    machine.succeed("test \"$(stat -c %U /var/lib/vorpal)\" = alice")
    machine.succeed("test -f /var/lib/vorpal/key/ca.key.pem")
    machine.succeed("su alice -c 'vorpal --version'")
    machine.succeed("su alice -c 'docker buildx version'")
    machine.succeed("${foreignHello}/bin/foreign-hello | grep 'foreign hello'")
  '';
}
