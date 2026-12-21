#!/usr/bin/env python3
"""Install the already-built app and update this user's launchers, without sudo."""
import argparse, os, shutil, subprocess
from pathlib import Path

def quote(value):
    return '"' + str(value).replace('\\', '\\\\').replace('"', '\\"').replace('`', '\\`').replace('$', '\\$') + '"'

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path)
    args = parser.parse_args()
    repo = Path(__file__).resolve().parents[1]
    source = args.binary or repo / 'src-tauri/target/debug/orquestra-ade'
    if not source.is_file():
        parser.error('Gere o app antes: npm run tauri -- build --debug --no-bundle')
    data = Path(os.environ.get('XDG_DATA_HOME', str(Path.home() / '.local/share')))
    install = data / 'orquestra-ade'
    (install / 'bin').mkdir(parents=True, exist_ok=True)
    binary = install / 'bin/orquestra-ade'
    temporary = binary.with_suffix('.new')
    shutil.copy2(source, temporary)
    if shutil.which('strip'):
        subprocess.run(['strip', '--strip-debug', str(temporary)], check=True)
    temporary.chmod(493)
    temporary.replace(binary)
    launcher = install / 'launch-desktop.py'
    shutil.copy2(repo / 'scripts/launch-desktop.py', launcher)
    launcher.chmod(493)
    icon = install / 'icon-orange-rounded.png'
    shutil.copy2(repo / 'src-tauri/icons/128x128@2x.png', icon)
    theme = data / 'icons/hicolor/256x256/apps'
    theme.mkdir(parents=True, exist_ok=True)
    shutil.copy2(icon, theme / 'com.orquestra.ade.png')
    applications = data / 'applications'
    applications.mkdir(parents=True, exist_ok=True)
    application = applications / 'com.orquestra.ade.desktop'
    execution = ' '.join(['/usr/bin/python3', quote(launcher), '--repo', quote(repo), '--binary', quote(binary)])
    content = '\n'.join(['[Desktop Entry]', 'Version=1.0', 'Type=Application', 'Name=Orquestra ADE', 'Comment=Seu assistente e seu time de agentes', f'Exec={execution}', 'TryExec=/usr/bin/python3', f'Icon={icon}', 'Terminal=false', 'Categories=Development;', 'StartupNotify=true', 'StartupWMClass=orquestra-ade', ''])
    desktop = Path(subprocess.check_output(['xdg-user-dir', 'DESKTOP'], text=True).strip())
    desktop.mkdir(exist_ok=True)
    shortcut = desktop / 'Orquestra ADE.desktop'
    for path in [application, shortcut]:
        path.write_text(content)
        path.chmod(493)
        subprocess.run(['desktop-file-validate', str(path)], check=True)
    subprocess.run(['update-desktop-database', str(applications)], check=True)
    subprocess.run(['gio', 'set', str(shortcut), 'metadata::trusted', 'true'], check=True)
    print(f'Aplicativo: {binary}\nMenu/barra: {application}\nÁrea de trabalho: {shortcut}')
if __name__ == '__main__':
    main()
