"""
Antigravity CLI Release Monitor
Легковесный фоновый монитор релизов GitHub для agy cli с уведомлениями на PyQt6.
Архитектура:
- Бесшумный трей без мелькания консолей (pythonw.exe)
- Экономичный опрос GitHub с поддержкой ETag (HTTP 304)
- Умный учет Rate Limit (X-RateLimit-Reset)
- Атомарная запись состояния со снапшотами (state.json.bak)
- Ротация логов (RotatingFileHandler до 256 КБ)
- Single-Instance IPC через локальный сокет
"""

import sys
import os
import json
import webbrowser
import winreg
import winsound
import logging
from logging.handlers import RotatingFileHandler
from datetime import datetime
from typing import List, Dict, Optional, Any

import requests
from PyQt6.QtCore import Qt, QThread, pyqtSignal, QTimer, QUrl
from PyQt6.QtNetwork import QLocalServer, QLocalSocket
from PyQt6.QtGui import (
    QIcon, QPixmap, QPainter, QColor, QFont, QPen, QBrush,
    QPainterPath
)
from PyQt6.QtWidgets import (
    QApplication, QDialog, QVBoxLayout, QHBoxLayout, QLabel,
    QPushButton, QTextBrowser, QSystemTrayIcon, QMenu, QWidget,
    QComboBox, QFrame
)

BASE_DIR = os.path.dirname(os.path.abspath(__file__))
CONFIG_PATH = os.path.join(BASE_DIR, "config.json")
STATE_PATH = os.path.join(BASE_DIR, "state.json")
STATE_BAK_PATH = os.path.join(BASE_DIR, "state.json.bak")
ICON_PATH = os.path.join(BASE_DIR, "icon.png")
LOG_PATH = os.path.join(BASE_DIR, "monitor.log")

REG_RUN_KEY = r"Software\Microsoft\Windows\CurrentVersion\Run"
REG_APP_NAME = "AntigravityMonitor"
SINGLE_INSTANCE_SERVER = "AntigravityMonitorSingleInstanceServer"

# Logging setup с ротацией до 256 КБ
logger = logging.getLogger("antigravity_monitor")
logger.setLevel(logging.INFO)
if not logger.handlers:
    rfh = RotatingFileHandler(LOG_PATH, maxBytes=256 * 1024, backupCount=1, encoding="utf-8")
    rfh.setFormatter(logging.Formatter("%(asctime)s [%(levelname)s] %(message)s"))
    logger.addHandler(rfh)


DEFAULT_CONFIG = {
    "repo": "google-antigravity/antigravity-cli",
    "check_interval_minutes": 10,
    "github_token": "",
    "autostart": True,
    "notify_on_first_run": True
}


def load_config() -> dict:
    if os.path.exists(CONFIG_PATH):
        try:
            with open(CONFIG_PATH, "r", encoding="utf-8") as f:
                cfg = json.load(f)
                return {**DEFAULT_CONFIG, **cfg}
        except Exception as e:
            logger.warning(f"Ошибка чтения {CONFIG_PATH}: {e}")
    save_config(DEFAULT_CONFIG)
    return DEFAULT_CONFIG.copy()


def save_config(cfg: dict):
    tmp_file = CONFIG_PATH + ".tmp"
    try:
        with open(tmp_file, "w", encoding="utf-8") as f:
            json.dump(cfg, f, indent=2, ensure_ascii=False)
        os.replace(tmp_file, CONFIG_PATH)
    except Exception as e:
        logger.error(f"Ошибка сохранения {CONFIG_PATH}: {e}")
        if os.path.exists(tmp_file):
            try:
                os.remove(tmp_file)
            except Exception:
                pass


def load_state() -> dict:
    candidates = [STATE_PATH, STATE_BAK_PATH]
    for p in candidates:
        if os.path.exists(p):
            try:
                with open(p, "r", encoding="utf-8") as f:
                    data = json.load(f)
                    if isinstance(data, dict):
                        return data
            except Exception as e:
                logger.warning(f"Ошибка чтения файла состояния {p}: {e}")
                continue

    return {
        "seen_tags": [],
        "last_notified_tag": "",
        "etag": "",
        "last_checked": ""
    }


def save_state(state: dict):
    tmp_file = STATE_PATH + ".tmp"
    try:
        with open(tmp_file, "w", encoding="utf-8") as f:
            json.dump(state, f, indent=2, ensure_ascii=False)

        # Создаем резервную копию перед перезаписью
        if os.path.exists(STATE_PATH):
            try:
                with open(STATE_PATH, "rb") as src, open(STATE_BAK_PATH, "wb") as dst:
                    dst.write(src.read())
            except Exception:
                pass

        os.replace(tmp_file, STATE_PATH)
    except Exception as e:
        logger.error(f"Ошибка атомарного сохранения {STATE_PATH}: {e}")
        if os.path.exists(tmp_file):
            try:
                os.remove(tmp_file)
            except Exception:
                pass


def get_pythonw_path() -> str:
    """Определяет корректный путь к pythonw.exe для скрытого фонового запуска."""
    current_exe = sys.executable
    if current_exe.lower().endswith("pythonw.exe"):
        return current_exe
    cand = current_exe.replace("python.exe", "pythonw.exe")
    if os.path.exists(cand):
        return cand
    cand_dir = os.path.join(os.path.dirname(current_exe), "pythonw.exe")
    if os.path.exists(cand_dir):
        return cand_dir
    return current_exe


def is_autostart_enabled() -> bool:
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, REG_RUN_KEY, 0, winreg.KEY_READ) as key:
            winreg.QueryValueEx(key, REG_APP_NAME)
            return True
    except FileNotFoundError:
        return False
    except Exception:
        return False


def set_autostart(enable: bool) -> bool:
    exe_to_use = get_pythonw_path()
    script_path = os.path.abspath(__file__)
    cmd = f'"{exe_to_use}" "{script_path}"'

    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, REG_RUN_KEY, 0, winreg.KEY_SET_VALUE) as key:
            if enable:
                winreg.SetValueEx(key, REG_APP_NAME, 0, winreg.REG_SZ, cmd)
                try:
                    winreg.DeleteValue(key, "AntigravityReleaseMonitor")
                except FileNotFoundError:
                    pass
            else:
                try:
                    winreg.DeleteValue(key, REG_APP_NAME)
                except FileNotFoundError:
                    pass
        return True
    except Exception as e:
        logger.error(f"Ошибка изменения автозапуска в реестре: {e}")
        return False


def create_app_icon() -> QIcon:
    if os.path.exists(ICON_PATH):
        return QIcon(ICON_PATH)

    icon = QIcon()
    for size in (16, 24, 32, 48, 64, 128, 256):
        pix = QPixmap(size, size)
        pix.fill(Qt.GlobalColor.transparent)
        p = QPainter(pix)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)

        path = QPainterPath()
        radius = max(3.0, size * 0.22)
        path.addRoundedRect(1, 1, size - 2, size - 2, radius, radius)
        p.fillPath(path, QColor("#1e1e2e"))
        p.strokePath(path, QPen(QColor("#89b4fa"), max(1.0, size * 0.05)))

        font_size = max(7, int(size * 0.38))
        font = QFont("Segoe UI", font_size, QFont.Weight.Bold)
        p.setFont(font)
        p.setPen(QColor("#89b4fa"))
        p.drawText(0, 0, size, size, Qt.AlignmentFlag.AlignCenter, "A")
        p.end()
        icon.addPixmap(pix)

    return icon


def format_iso_date(iso_str: Optional[str]) -> str:
    if not iso_str:
        return "Дата не указана"
    try:
        dt = datetime.fromisoformat(iso_str.replace("Z", "+00:00"))
        local_dt = dt.astimezone()
        return local_dt.strftime("%d.%m.%Y в %H:%M")
    except Exception:
        return iso_str


class ReleaseCheckWorker(QThread):
    new_releases_signal = pyqtSignal(list)       # list of releases
    no_update_signal = pyqtSignal(str)           # latest tag
    rate_limit_signal = pyqtSignal(int)          # reset timestamp
    error_signal = pyqtSignal(str)               # error message

    def __init__(self, repo: str, token: str, is_manual: bool = False):
        super().__init__()
        self.repo = repo
        self.token = token.strip() if token else ""
        self.is_manual = is_manual

    def run(self):
        url = f"https://api.github.com/repos/{self.repo}/releases?per_page=15"
        headers = {
            "User-Agent": "Antigravity-Monitor-PyQt",
            "Accept": "application/vnd.github.v3+json"
        }
        if self.token:
            headers["Authorization"] = f"Bearer {self.token}"

        state = load_state()
        etag = state.get("etag", "")
        if etag and not self.is_manual:
            headers["If-None-Match"] = etag

        try:
            logger.info(f"Проверка релизов: repo={self.repo}, manual={self.is_manual}, etag={bool(etag)}")
            resp = requests.get(url, headers=headers, timeout=12)

            # Проверка лимитов GitHub API
            remaining = resp.headers.get("X-RateLimit-Remaining")
            reset_ts = resp.headers.get("X-RateLimit-Reset")
            if remaining is not None and int(remaining) <= 0:
                reset_int = int(reset_ts) if reset_ts else int(datetime.now().timestamp() + 3600)
                logger.warning(f"Лимит GitHub API исчерпан! Сброс в {datetime.fromtimestamp(reset_int).strftime('%H:%M:%S')}")
                self.rate_limit_signal.emit(reset_int)
                return

            if resp.status_code == 304:
                latest_tag = state.get("last_notified_tag", "")
                logger.info(f"GitHub 304 Not Modified: нет новых релизов (текущий: {latest_tag})")
                self.no_update_signal.emit(latest_tag)
                return

            if resp.status_code != 200:
                err_msg = f"GitHub API вернул статус {resp.status_code}: {resp.text[:150]}"
                logger.warning(err_msg)
                self.error_signal.emit(err_msg)
                return

            releases = resp.json()
            if not isinstance(releases, list):
                err_msg = "Некорректный ответ от GitHub API (ожидался список)."
                logger.error(err_msg)
                self.error_signal.emit(err_msg)
                return

            active_releases = [r for r in releases if not r.get("draft", False)]
            if not active_releases:
                logger.info("Нет активных релизов в репозитории.")
                self.no_update_signal.emit("")
                return

            new_etag = resp.headers.get("ETag", "")
            seen_tags = set(state.get("seen_tags", []))
            config = load_config()

            # Первый запуск
            if not seen_tags:
                new_seen = [r["tag_name"] for r in active_releases]
                state["seen_tags"] = new_seen
                state["last_notified_tag"] = active_releases[0]["tag_name"]
                state["etag"] = new_etag
                state["last_checked"] = datetime.now().isoformat()
                save_state(state)
                logger.info(f"Инициализация: сохранены теги {new_seen[:5]}..., актуальный: {active_releases[0]['tag_name']}")

                if config.get("notify_on_first_run", True):
                    logger.info(f"Первый запуск: показываем релиз {active_releases[0]['tag_name']}")
                    self.new_releases_signal.emit([active_releases[0]])
                else:
                    self.no_update_signal.emit(active_releases[0]["tag_name"])
                return

            # Выбираем только новые теги
            unseen = [r for r in active_releases if r["tag_name"] not in seen_tags]

            for r in unseen:
                seen_tags.add(r["tag_name"])
            state["seen_tags"] = list(seen_tags)
            if unseen:
                state["last_notified_tag"] = unseen[0]["tag_name"]
            state["etag"] = new_etag
            state["last_checked"] = datetime.now().isoformat()
            save_state(state)

            if unseen:
                logger.info(f"Обнаружены новые релизы: {[r['tag_name'] for r in unseen]}")
                self.new_releases_signal.emit(unseen)
            else:
                logger.info(f"Новых релизов нет. Актуальный: {active_releases[0]['tag_name']}")
                self.no_update_signal.emit(active_releases[0]["tag_name"])

        except Exception as e:
            err_msg = f"Ошибка подключения: {e}"
            logger.error(err_msg)
            self.error_signal.emit(err_msg)


class ReleaseNotificationDialog(QDialog):
    def __init__(self, releases: List[Dict[str, Any]], parent=None):
        super().__init__(parent)
        self.releases = releases
        self.current_index = 0

        self.setWindowTitle("🚀 Antigravity CLI — Обновление!")
        self.resize(740, 580)
        self.setWindowIcon(create_app_icon())

        self.setWindowFlags(
            Qt.WindowType.Window |
            Qt.WindowType.WindowStaysOnTopHint
        )

        self.apply_styles()
        self.init_ui()
        self.update_view()

    def apply_styles(self):
        self.setStyleSheet("""
            QDialog {
                background-color: #181825;
                color: #cdd6f4;
                font-family: "Segoe UI", sans-serif;
            }
            QLabel {
                color: #cdd6f4;
            }
            QComboBox {
                background-color: #313244;
                color: #cdd6f4;
                border: 1px solid #45475a;
                border-radius: 6px;
                padding: 6px 12px;
                font-size: 13px;
                font-weight: bold;
            }
            QComboBox::drop-down {
                border: none;
                width: 24px;
            }
            QComboBox QAbstractItemView {
                background-color: #313244;
                color: #cdd6f4;
                selection-background-color: #89b4fa;
                selection-color: #11111b;
                border: 1px solid #45475a;
            }
            QTextBrowser {
                background-color: #1e1e2e;
                color: #cdd6f4;
                border: 1px solid #313244;
                border-radius: 8px;
                padding: 14px;
                font-size: 13px;
                line-height: 1.5;
            }
            QPushButton {
                background-color: #313244;
                color: #cdd6f4;
                border: 1px solid #45475a;
                border-radius: 6px;
                padding: 8px 14px;
                font-size: 12px;
                font-weight: 500;
            }
            QPushButton:hover {
                background-color: #45475a;
                border-color: #89b4fa;
            }
            QPushButton:pressed {
                background-color: #585b70;
            }
            QPushButton#primaryBtn {
                background-color: #89b4fa;
                color: #11111b;
                border: none;
                font-weight: bold;
            }
            QPushButton#primaryBtn:hover {
                background-color: #b4befe;
            }
            QPushButton#downloadBtn {
                background-color: #a6e3a1;
                color: #11111b;
                border: none;
                font-weight: bold;
            }
            QPushButton#downloadBtn:hover {
                background-color: #94e2d5;
            }
        """)

    def init_ui(self):
        main_layout = QVBoxLayout(self)
        main_layout.setContentsMargins(20, 20, 20, 20)
        main_layout.setSpacing(14)

        # Header bar
        header_layout = QHBoxLayout()

        self.title_label = QLabel("🚀 Доступна новая версия!")
        self.title_label.setFont(QFont("Segoe UI", 16, QFont.Weight.Bold))
        self.title_label.setStyleSheet("color: #89b4fa;")
        header_layout.addWidget(self.title_label)

        header_layout.addStretch()

        self.combo_box = QComboBox()
        for r in self.releases:
            tag = r.get("tag_name", "Unknown")
            self.combo_box.addItem(f"Версия {tag}")
        self.combo_box.currentIndexChanged.connect(self.on_version_selected)
        if len(self.releases) > 1:
            header_layout.addWidget(QLabel("Версия:"))
            header_layout.addWidget(self.combo_box)
        else:
            self.combo_box.setVisible(False)

        main_layout.addLayout(header_layout)

        # Info card
        self.info_frame = QFrame()
        self.info_frame.setStyleSheet("background-color: #252538; border-radius: 8px; padding: 10px;")
        info_layout = QHBoxLayout(self.info_frame)
        info_layout.setContentsMargins(12, 8, 12, 8)

        self.badge_tag = QLabel()
        self.badge_tag.setFont(QFont("Segoe UI", 13, QFont.Weight.Bold))
        self.badge_tag.setStyleSheet("color: #a6e3a1; background-color: #1e1e2e; border-radius: 4px; padding: 4px 10px;")
        info_layout.addWidget(self.badge_tag)

        self.date_label = QLabel()
        self.date_label.setFont(QFont("Segoe UI", 11))
        self.date_label.setStyleSheet("color: #a6adc8;")
        info_layout.addWidget(self.date_label)

        info_layout.addStretch()

        self.status_tag = QLabel("НОВЫЙ РЕЛИЗ")
        self.status_tag.setFont(QFont("Segoe UI", 9, QFont.Weight.Bold))
        self.status_tag.setStyleSheet("color: #fab387; background: #313244; border-radius: 4px; padding: 3px 8px;")
        info_layout.addWidget(self.status_tag)

        main_layout.addWidget(self.info_frame)

        # Release Notes Body
        self.text_browser = QTextBrowser()
        self.text_browser.setOpenExternalLinks(True)
        main_layout.addWidget(self.text_browser)

        # Bottom buttons
        btn_layout = QHBoxLayout()
        btn_layout.setSpacing(8)

        self.download_btn = QPushButton("⬇️ Скачать Windows x64 (.zip)")
        self.download_btn.setObjectName("downloadBtn")
        self.download_btn.clicked.connect(self.download_asset)
        btn_layout.addWidget(self.download_btn)

        self.github_btn = QPushButton("🌐 Открыть на GitHub")
        self.github_btn.setObjectName("primaryBtn")
        self.github_btn.clicked.connect(self.open_github)
        btn_layout.addWidget(self.github_btn)

        self.copy_cmd_btn = QPushButton("⚡ Команда обновления")
        self.copy_cmd_btn.clicked.connect(self.copy_update_cmd)
        btn_layout.addWidget(self.copy_cmd_btn)

        self.copy_btn = QPushButton("📋 Ссылка")
        self.copy_btn.clicked.connect(self.copy_link)
        btn_layout.addWidget(self.copy_btn)

        btn_layout.addStretch()

        self.close_btn = QPushButton("Закрыть")
        self.close_btn.clicked.connect(self.accept)
        btn_layout.addWidget(self.close_btn)

        main_layout.addLayout(btn_layout)

    def on_version_selected(self, index: int):
        self.current_index = index
        self.update_view()

    def get_current_release(self) -> Dict[str, Any]:
        return self.releases[self.current_index]

    def update_view(self):
        rel = self.get_current_release()
        tag = rel.get("tag_name", "—")
        date_str = format_iso_date(rel.get("published_at"))
        body = rel.get("body", "").strip() or "*(Описание изменений отсутствует)*"

        self.badge_tag.setText(f"v{tag}")
        self.date_label.setText(f"Опубликовано: {date_str}")
        self.text_browser.setMarkdown(body)

        assets = rel.get("assets", [])
        win_asset = next((a for a in assets if "windows_x64" in a.get("name", "").lower()), None)
        if win_asset:
            self.download_btn.setVisible(True)
            self.download_btn.setText(f"⬇️ Скачать {win_asset.get('name')}")
        else:
            self.download_btn.setVisible(False)

    def open_github(self):
        rel = self.get_current_release()
        url = rel.get("html_url")
        if url:
            webbrowser.open(url)

    def download_asset(self):
        rel = self.get_current_release()
        assets = rel.get("assets", [])
        win_asset = next((a for a in assets if "windows_x64" in a.get("name", "").lower()), None)
        if win_asset and win_asset.get("browser_download_url"):
            webbrowser.open(win_asset["browser_download_url"])
        else:
            self.open_github()

    def copy_update_cmd(self):
        cmd = "npm install -g @google/antigravity"
        QApplication.clipboard().setText(cmd)
        self.copy_cmd_btn.setText("✓ Скопировано!")
        QTimer.singleShot(2000, lambda: self.copy_cmd_btn.setText("⚡ Команда обновления"))

    def copy_link(self):
        rel = self.get_current_release()
        url = rel.get("html_url", "")
        if url:
            QApplication.clipboard().setText(url)
            self.copy_btn.setText("✓ Скопировано!")
            QTimer.singleShot(2000, lambda: self.copy_btn.setText("📋 Ссылка"))


class AntigravityMonitorApp:
    def __init__(self):
        self.app = QApplication(sys.argv)
        self.app.setQuitOnLastWindowClosed(False)
        self.config = load_config()
        self.active_dialog: Optional[ReleaseNotificationDialog] = None
        self.worker: Optional[ReleaseCheckWorker] = None

        if self.config.get("autostart", True):
            if not is_autostart_enabled():
                set_autostart(True)

        self.init_tray()

        interval_ms = max(1, self.config.get("check_interval_minutes", 10)) * 60 * 1000
        self.timer = QTimer()
        self.timer.timeout.connect(lambda: self.check_for_updates(is_manual=False))
        self.timer.start(interval_ms)

        QTimer.singleShot(1000, lambda: self.check_for_updates(is_manual=False))

    def init_tray(self):
        self.tray = QSystemTrayIcon(create_app_icon(), self.app)
        self.tray.setToolTip("Antigravity CLI Monitor: запуск...")

        self.menu = QMenu()
        self.menu.setStyleSheet("""
            QMenu {
                background-color: #1e1e2e;
                color: #cdd6f4;
                border: 1px solid #313244;
                padding: 4px;
                font-family: "Segoe UI", sans-serif;
            }
            QMenu::item {
                padding: 6px 20px;
                border-radius: 4px;
            }
            QMenu::item:selected {
                background-color: #45475a;
                color: #89b4fa;
            }
            QMenu::separator {
                height: 1px;
                background-color: #313244;
                margin: 4px 6px;
            }
        """)

        self.action_check = self.menu.addAction("🔍 Проверить обновления сейчас")
        self.action_check.triggered.connect(lambda: self.check_for_updates(is_manual=True))

        self.action_show_last = self.menu.addAction("📦 Показать текущую версию")
        self.action_show_last.triggered.connect(self.show_cached_release)

        self.menu.addSeparator()

        self.action_autostart = self.menu.addAction("☑️ Автозагрузка при старте Windows")
        self.action_autostart.setCheckable(True)
        self.action_autostart.setChecked(is_autostart_enabled())
        self.action_autostart.triggered.connect(self.toggle_autostart)

        self.action_repo = self.menu.addAction("🌐 Репозиторий на GitHub")
        self.action_repo.triggered.connect(
            lambda: webbrowser.open(f"https://github.com/{self.config.get('repo', 'google-antigravity/antigravity-cli')}")
        )

        self.action_folder = self.menu.addAction("📂 Открыть папку программы")
        self.action_folder.triggered.connect(lambda: os.startfile(BASE_DIR))

        self.menu.addSeparator()

        self.action_exit = self.menu.addAction("❌ Выход")
        self.action_exit.triggered.connect(self.exit_app)

        self.tray.setContextMenu(self.menu)
        self.tray.activated.connect(self.on_tray_activated)
        self.tray.show()

    def on_tray_activated(self, reason):
        if reason in (QSystemTrayIcon.ActivationReason.DoubleClick, QSystemTrayIcon.ActivationReason.Trigger):
            self.show_cached_release()

    def toggle_autostart(self):
        new_state = self.action_autostart.isChecked()
        set_autostart(new_state)
        self.config["autostart"] = new_state
        save_config(self.config)
        status_text = "включена" if new_state else "отключена"
        self.tray.showMessage(
            "Автозагрузка",
            f"Автозагрузка Antigravity Monitor {status_text}.",
            QSystemTrayIcon.MessageIcon.Information,
            3000
        )

    def check_for_updates(self, is_manual: bool = False):
        if self.worker and self.worker.isRunning():
            if is_manual:
                self.tray.showMessage("Проверка", "Проверка уже выполняется...", QSystemTrayIcon.MessageIcon.Information, 2000)
            return

        self.tray.setToolTip("Antigravity CLI Monitor: проверка GitHub...")

        self.worker = ReleaseCheckWorker(
            repo=self.config.get("repo", "google-antigravity/antigravity-cli"),
            token=self.config.get("github_token", ""),
            is_manual=is_manual
        )
        self.worker.new_releases_signal.connect(self.on_new_releases)
        self.worker.no_update_signal.connect(self.on_no_updates)
        self.worker.rate_limit_signal.connect(self.on_rate_limit)
        self.worker.error_signal.connect(self.on_check_error)
        self.worker.start()

    def on_new_releases(self, releases: List[Dict[str, Any]]):
        latest = releases[0]
        tag = latest.get("tag_name", "Новая версия")
        self.tray.setToolTip(f"Antigravity CLI Monitor: v{tag} (доступно обновление)")

        try:
            winsound.MessageBeep(winsound.MB_ICONASTERISK)
        except Exception:
            pass

        count = len(releases)
        msg_body = f"Вышла версия {tag}!" if count == 1 else f"Вышло {count} новых обновлений (последнее: {tag})!"
        self.tray.showMessage(
            "🚀 Новое обновление Antigravity CLI",
            f"{msg_body}\nКликните, чтобы посмотреть изменения.",
            QSystemTrayIcon.MessageIcon.Information,
            7000
        )

        self.show_release_dialog(releases)

    def on_no_updates(self, latest_tag: str):
        if latest_tag:
            self.tray.setToolTip(f"Antigravity CLI Monitor: v{latest_tag} (актуально)")
            self.action_show_last.setText(f"📦 Показать текущую версию ({latest_tag})")
        else:
            self.tray.setToolTip("Antigravity CLI Monitor: всё обновлено")

    def on_rate_limit(self, reset_timestamp: int):
        reset_str = datetime.fromtimestamp(reset_timestamp).strftime("%H:%M")
        self.tray.setToolTip(f"Antigravity CLI: лимит API (сброс в {reset_str})")

    def on_check_error(self, err_msg: str):
        self.tray.setToolTip(f"Antigravity CLI Monitor: ошибка сети ({datetime.now().strftime('%H:%M')})")

    def show_release_dialog(self, releases: List[Dict[str, Any]]):
        if self.active_dialog:
            try:
                self.active_dialog.close()
            except Exception:
                pass
        self.active_dialog = ReleaseNotificationDialog(releases)
        self.active_dialog.setWindowState(self.active_dialog.windowState() & ~Qt.WindowState.WindowMinimized | Qt.WindowState.WindowActive)
        self.active_dialog.show()
        self.active_dialog.raise_()
        self.active_dialog.activateWindow()

    def show_cached_release(self):
        state = load_state()
        cached_tag = state.get("last_notified_tag", "")

        repo = self.config.get("repo", "google-antigravity/antigravity-cli")
        token = self.config.get("github_token", "")
        headers = {"User-Agent": "Antigravity-Monitor-PyQt"}
        if token:
            headers["Authorization"] = f"Bearer {token}"

        try:
            url = f"https://api.github.com/repos/{repo}/releases?per_page=5"
            r = requests.get(url, headers=headers, timeout=10)
            if r.status_code == 200:
                rels = [x for x in r.json() if not x.get("draft", False)]
                if rels:
                    self.show_release_dialog(rels)
                    return
        except Exception as e:
            logger.warning(f"Ошибка получения релиза: {e}")

        self.tray.showMessage("Antigravity Monitor", "Не удалось загрузить данные о релизе.", QSystemTrayIcon.MessageIcon.Warning, 3000)

    def exit_app(self):
        logger.info("Завершение работы приложения...")
        if self.worker and self.worker.isRunning():
            self.worker.terminate()
            self.worker.wait()
        if hasattr(self, "local_server") and self.local_server:
            self.local_server.close()
        self.app.quit()

    def run(self):
        self.local_server = QLocalServer()
        QLocalServer.removeServer(SINGLE_INSTANCE_SERVER)
        if self.local_server.listen(SINGLE_INSTANCE_SERVER):
            self.local_server.newConnection.connect(self.on_local_connection)
            logger.info(f"Локальный IPC сервер слушает: {SINGLE_INSTANCE_SERVER}")

        logger.info("Приложение Antigravity Monitor успешно запущено.")
        return self.app.exec()

    def on_local_connection(self):
        client = self.local_server.nextPendingConnection()
        if client:
            if client.waitForReadyRead(600):
                msg = bytes(client.readAll()).decode("utf-8", errors="ignore").strip()
                logger.info(f"Получено IPC сообщение: {msg}")
            client.disconnectFromServer()
            self.show_cached_release()


def send_to_running_instance(msg: str = "SHOW") -> bool:
    socket = QLocalSocket()
    socket.connectToServer(SINGLE_INSTANCE_SERVER)
    if socket.waitForConnected(800):
        socket.write(msg.encode("utf-8"))
        socket.waitForBytesWritten(800)
        socket.disconnectFromServer()
        return True
    return False


def main():
    if "--install-autostart" in sys.argv:
        success = set_autostart(True)
        print("Автозапуск успешно включен." if success else "Ошибка включения автозапуска.")
        return

    if "--remove-autostart" in sys.argv:
        success = set_autostart(False)
        print("Автозапуск отключен." if success else "Ошибка отключения автозапуска.")
        return

    if send_to_running_instance("SHOW"):
        print("Antigravity Monitor уже запущен в фоновом режиме. Окно открыто.")
        return

    app = AntigravityMonitorApp()
    sys.exit(app.run())


if __name__ == "__main__":
    main()
