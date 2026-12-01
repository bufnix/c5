{
  description = "diagrammer development environment";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";

  outputs =
    { nixpkgs, ... }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "x86_64-darwin"
        "aarch64-darwin"
      ];
      forAllSystems = nixpkgs.lib.genAttrs systems;
    in
    {
      devShells = forAllSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          inherit (pkgs) lib stdenv;
        in
        {
          default = pkgs.mkShell (
            {
              packages = [
                pkgs.mise
                pkgs.pkg-config
              ]
              ++ lib.optional stdenv.hostPlatform.isLinux pkgs.mold;
              buildInputs = [ pkgs.openssl ];
            }
            // lib.optionalAttrs stdenv.hostPlatform.isLinux {
              MISE_DISABLE_TOOLS = "mold";
              NIX_LD = lib.fileContents "${stdenv.cc}/nix-support/dynamic-linker";
              NIX_LD_LIBRARY_PATH = lib.makeLibraryPath [
                stdenv.cc.cc.lib
                pkgs.zlib
              ];
            }
          );
        }
      );
    };
}
