# Built by the release workflow from a source archive of this repository:
#   rpmbuild -ba --define "app_version 1.2.3" packaging/xcp-manager.spec
%{!?app_version:%{error:give --define "app_version x.y.z"}}
%{!?app_release:%global app_release 1}

# cargo's release profile writes no debug information to split out.
%global debug_package %{nil}
# No LTO flags for any C code cargo compiles.
%global _lto_cflags %{nil}

Name:           xcp-manager
Version:        %{app_version}
# No %{?dist}: one package for every supported Fedora, built on the oldest.
Release:        %{app_release}
Summary:        Desktop console for XCP-ng pools

# MIT: the application. OFL-1.1: the Inter font built into the program.
License:        MIT AND OFL-1.1
URL:            https://github.com/acebmxer/xcp-manager
Source0:        %{name}-%{version}.tar.gz

ExclusiveArch:  x86_64 aarch64

BuildRequires:  cargo
BuildRequires:  rust
BuildRequires:  gcc
BuildRequires:  desktop-file-utils
BuildRequires:  pkgconf-pkg-config
BuildRequires:  openssl-devel
BuildRequires:  libxkbcommon-devel
BuildRequires:  wayland-devel
BuildRequires:  libX11-devel
BuildRequires:  libXcursor-devel
BuildRequires:  libXrandr-devel
BuildRequires:  libXi-devel
BuildRequires:  mesa-libGL-devel

# Loaded while the program runs, so rpm cannot detect them.
Requires:       libxkbcommon
Requires:       libxkbcommon-x11
Requires:       libwayland-client
Requires:       libwayland-cursor
Requires:       libwayland-egl
Requires:       fontconfig
Requires:       libX11
Requires:       libX11-xcb
Requires:       libXcursor
Requires:       libXrandr
Requires:       libXi
Requires:       vulkan-loader
Requires:       libglvnd-egl
Requires:       libglvnd-glx
Requires:       mesa-dri-drivers
Requires:       mesa-vulkan-drivers
Requires:       hicolor-icon-theme

%description
A desktop console for XCP-ng pools: browse servers and virtual machines, use
their consoles, and start, shut down, reboot or suspend them.

%prep
%autosetup -n %{name}-%{version}

%build
# Downloads the crates pinned in Cargo.lock, so the build needs network access.
cargo build --release --locked

%install
install -Dpm755 target/release/%{name} %{buildroot}%{_bindir}/%{name}
install -Dpm644 packaging/%{name}.desktop %{buildroot}%{_datadir}/applications/%{name}.desktop
install -Dpm644 packaging/%{name}.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/%{name}.svg
# All the licenses are named LICENSE*, so they are installed side by side.
cp -p assets/fonts/LICENSE-Inter.txt assets/fonts/LICENSE-NerdFontsSymbols.txt .

%check
desktop-file-validate %{buildroot}%{_datadir}/applications/%{name}.desktop

%files
%license LICENSE LICENSE-Inter.txt LICENSE-NerdFontsSymbols.txt
%doc README.md
%{_bindir}/%{name}
%{_datadir}/applications/%{name}.desktop
%{_datadir}/icons/hicolor/scalable/apps/%{name}.svg

%changelog
