# Bevel Frutivia — .rpm binário (Fedora/openSUSE) a partir do tarball
# gerado por platform/linux/packaging/package.sh. O binário é o portátil
# (glibc >= 2.31, ver build-portable.sh); este spec só o instala, não
# compila. Uso:
#   rpmbuild -bb bevel-frutivia.spec \
#     --define "_sourcedir $PWD/target/portable/dist"
# Ainda não validado com rpmbuild (ferramenta ausente na VM de build);
# sintaxe conferida à mão. Não publicar antes de gerar e inspecionar o
# .rpm numa máquina Fedora/openSUSE.
Name:           bevel-frutivia
Version:        0.2.0
Release:        1%{?dist}
Summary:        Bevel Frutivia classic taskbar for Linux
License:        GPL-3.0-or-later
URL:            https://github.com/AndrewLimaOS/bevel-frutivia
Source0:        bevel-frutivia-%{version}-x86_64-linux.tar.gz
ExclusiveArch:  x86_64
Requires:       glibc >= 2.31
Requires:       libX11
# Binário pré-compilado: sem debuginfo e sem strip adicional do rpmbuild.
%global debug_package %{nil}
%global __strip /bin/true

%description
The classic Windows-era taskbar (95/98/2000/XP/Vista/7 looks) and the
Frutivia glass flavor as a resident Linux panel: EWMH strut on X11,
layer-shell on Wayland compositors that offer it (KWin, wlroots),
XWayland fallback where they do not (GNOME/Mutter, Cinnamon Wayland).

%prep
%setup -q -n bevel-frutivia-%{version}-x86_64-linux

%build
# Nada a compilar: o tarball já traz o binário portátil.

%install
mkdir -p %{buildroot}%{_bindir} %{buildroot}%{_datadir}/applications \
    %{buildroot}%{_datadir}/cinnamon/applets
install -m755 usr/bin/bevel-linux %{buildroot}%{_bindir}/bevel-linux
install -m644 usr/share/applications/bevel-frutivia.desktop \
    %{buildroot}%{_datadir}/applications/
cp -r usr/share/cinnamon/applets/bevel-frutivia@andrewlima \
    %{buildroot}%{_datadir}/cinnamon/applets/

%files
%license usr/share/doc/bevel-frutivia/LICENSE
%doc usr/share/doc/bevel-frutivia/README-linux.md
%{_bindir}/bevel-linux
%{_datadir}/applications/bevel-frutivia.desktop
%{_datadir}/cinnamon/applets/bevel-frutivia@andrewlima/

%changelog
* Wed Dec 16 2026 Andrew Lima - 0.2.0-1
- Initial binary package from the portable (glibc 2.31) tarball.
