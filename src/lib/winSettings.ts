// Windows Settings pages the search bar can open (« bluetooth », « schermo » -> ms-settings:bluetooth), and the
// admin tools of the Win+X menu that are not Start entries (« gestione dispositivi »): `winx:<id>` -> `open_winx_item`;
// any other uri is an `open_target` name (« cestino » -> the Recycle Bin in Explorer).
// Words in several languages (no short ones: « red » would also catch « reddit »); the page's translated label matches too (SearchWidget).

import type { TranslationKey } from "../i18n";

export const WIN_SETTINGS: { uri: string; label: TranslationKey; words: string[] }[] = [
  { uri: "ms-settings:display", label: "winset.display", words: ["display", "screen", "resolution", "scale", "schermo", "risoluzione", "écran", "affichage", "pantalla", "bildschirm", "anzeige", "beeldscherm", "tela", "ekran"] },
  { uri: "ms-settings:nightlight", label: "winset.nightlight", words: ["night light", "luce notturna", "éclairage nocturne", "luz nocturna", "nachtmodus", "nachtlampje", "luz noturna", "gece ışığı"] },
  { uri: "ms-settings:sound", label: "winset.sound", words: ["sound", "audio", "speakers", "suono", "audio", "sonido", "sound", "geluid", "som", "ses"] },
  { uri: "ms-settings:notifications", label: "winset.notifications", words: ["notifications", "notifiche", "notificaciones", "benachrichtigungen", "meldingen", "notificações", "bildirimler"] },
  { uri: "ms-settings:powersleep", label: "winset.power", words: ["power", "battery", "energy", "alimentazione", "batteria", "energia", "alimentation", "batterie", "énergie", "energía", "batería", "akku", "energie", "accu", "bateria", "güç"] },
  { uri: "ms-settings:storagesense", label: "winset.storage", words: ["storage", "disk space", "archiviazione", "spazio", "stockage", "almacenamiento", "speicher", "opslag", "armazenamento", "depolama"] },
  { uri: "ms-settings:bluetooth", label: "winset.bluetooth", words: ["bluetooth", "devices", "dispositivi", "périphériques", "dispositivos", "geräte", "apparaten", "cihazlar"] },
  { uri: "ms-settings:network-wifi", label: "winset.wifi", words: ["wifi", "wi-fi", "wireless", "network", "rete", "réseau", "netzwerk", "netwerk", "rede", "ağ"] },
  { uri: "ms-settings:network-vpn", label: "winset.vpn", words: ["vpn"] },
  { uri: "ms-settings:personalization-background", label: "winset.wallpaper", words: ["wallpaper", "background", "sfondo", "fond d'écran", "arrière-plan", "fondo", "hintergrund", "achtergrond", "papel de parede", "duvar kağıdı"] },
  { uri: "ms-settings:colors", label: "winset.colors", words: ["colors", "colours", "theme", "dark mode", "colori", "tema", "couleurs", "thème", "colores", "farben", "design", "kleuren", "cores", "renkler"] },
  { uri: "ms-settings:appsfeatures", label: "winset.apps", words: ["installed apps", "programs", "uninstall", "app installate", "programmi", "disinstalla", "applications", "programmes", "aplicaciones", "programas", "apps", "programme", "deinstallieren", "uygulamalar"] },
  { uri: "ms-settings:defaultapps", label: "winset.defaultApps", words: ["default apps", "app predefinite", "applications par défaut", "aplicaciones predeterminadas", "standard-apps", "standaard-apps", "aplicativos padrão", "varsayılan"] },
  { uri: "ms-settings:startupapps", label: "winset.startupApps", words: ["startup", "avvio automatico", "esecuzione automatica", "démarrage", "inicio", "autostart", "opstarten", "inicialização", "başlangıç"] },
  { uri: "ms-settings:dateandtime", label: "winset.dateTime", words: ["date and time", "clock", "data e ora", "timezone", "orologio", "fuso orario", "heure", "fuseau", "fecha", "datum", "uhrzeit", "zeitzone", "tarih"] },
  { uri: "ms-settings:regionlanguage", label: "winset.language", words: ["language", "lingua", "langue", "idioma", "sprache", "taal", "dil"] },
  { uri: "ms-settings:windowsupdate", label: "winset.update", words: ["windows update", "update", "aggiornamenti", "aggiorna", "mise à jour", "actualización", "aktualisierung", "bijwerken", "atualização", "güncelleme"] },
  { uri: "ms-settings:mousetouchpad", label: "winset.mouse", words: ["mouse", "touchpad", "souris", "ratón", "maus", "muis"] },
  { uri: "ms-settings:privacy", label: "winset.privacy", words: ["privacy", "confidentialité", "privacidad", "datenschutz", "privacidade", "gizlilik"] },
  { uri: "ms-settings:about", label: "winset.about", words: ["about", "system info", "pc name", "informazioni", "info sistema", "à propos", "acerca de", "sobre", "hakkında"] },
  { uri: "winx:devmgmt", label: "winx.devmgmt", words: ["device manager", "devmgmt", "gestione dispositivi", "gestore dispositivi", "gestionnaire de périphériques", "administrador de dispositivos", "geräte-manager", "apparaatbeheer", "gerenciador de dispositivos", "aygıt yöneticisi"] },
  { uri: "winx:diskmgmt", label: "winx.diskmgmt", words: ["disk management", "diskmgmt", "partition", "gestione disco", "gestione dischi", "partizioni", "gestion des disques", "administración de discos", "datenträgerverwaltung", "schijfbeheer", "gerenciamento de disco", "disk yönetimi"] },
  { uri: "winx:compmgmt", label: "winx.compmgmt", words: ["computer management", "compmgmt", "gestione computer", "gestion de l'ordinateur", "administración de equipos", "computerverwaltung", "computerbeheer", "gerenciamento do computador", "bilgisayar yönetimi"] },
  { uri: "winx:eventvwr", label: "winx.eventvwr", words: ["event viewer", "eventvwr", "visualizzatore eventi", "registro eventi", "observateur d'événements", "visor de eventos", "ereignisanzeige", "logboeken", "visualizador de eventos", "olay görüntüleyicisi"] },
  { uri: "winx:network", label: "winx.network", words: ["network connections", "ncpa", "adapter", "connessioni di rete", "schede di rete", "connexions réseau", "conexiones de red", "netzwerkverbindungen", "netwerkverbindingen", "conexões de rede", "ağ bağlantıları"] },
  { uri: "recycle-bin", label: "folders.recycle", words: ["recycle bin", "trash", "cestino", "corbeille", "papelera", "papierkorb", "prullenbak", "lixeira", "geri dönüşüm", "корзина", "ごみ箱", "휴지통", "回收站"] },
];
