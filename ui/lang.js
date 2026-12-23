// Other languages. The English words are the key: whatever appears on screen
// and is listed here is swapped. What isn't listed stays in English.
const LANGUAGES=[['en','English'],['hi','हिन्दी'],['mr','मराठी'],['es','Español'],['fr','Français'],['de','Deutsch']];
// English | Hindi | Marathi | Spanish | French | German
const WORDS=`
Home|होम|मुख्य|Inicio|Accueil|Start
Music|संगीत|संगीत|Música|Musique|Musik
Stash|संग्रह|संग्रह|Guardado|Réserve|Ablage
Time|समय|वेळ|Tiempo|Temps|Zeit
AI|AI|AI|IA|IA|KI
PC|PC|PC|PC|PC|PC
Tools|औज़ार|साधने|Herramientas|Outils|Werkzeuge
Look|रूप|रूप|Aspecto|Apparence|Aussehen
Today|आज|आज|Hoy|Aujourd’hui|Heute
Weather|मौसम|हवामान|Clima|Météo|Wetter
Prayer|नमाज़|नमाज|Oración|Prière|Gebet
Search|खोज|शोध|Buscar|Recherche|Suche
Alerts|सूचनाएँ|सूचना|Avisos|Alertes|Hinweise
Player|प्लेयर|प्लेयर|Reproductor|Lecteur|Player
Sounds|ध्वनियाँ|ध्वनी|Sonidos|Sons|Klänge
Breathe|साँस|श्वास|Respirar|Respirer|Atmen
Clipboard|क्लिपबोर्ड|क्लिपबोर्ड|Portapapeles|Presse-papiers|Zwischenablage
Notes|नोट्स|टिपा|Notas|Notes|Notizen
To do|करने के काम|करायची कामे|Tareas|À faire|Aufgaben
Links|लिंक|दुवे|Enlaces|Liens|Links
Shelf|शेल्फ़|शेल्फ|Estante|Étagère|Regal
Drop|भेजें|पाठवा|Enviar|Envoi|Senden
Timers|टाइमर|टायमर|Temporizadores|Minuteurs|Timer
Calendar|कैलेंडर|दिनदर्शिका|Calendario|Calendrier|Kalender
World|विश्व|जग|Mundo|Monde|Welt
Screen|स्क्रीन|स्क्रीन|Pantalla|Écran|Bildschirm
Ask|पूछें|विचारा|Preguntar|Demander|Fragen
Translate|अनुवाद|भाषांतर|Traducir|Traduire|Übersetzen
Code|कोड|कोड|Código|Code|Code
Usage|उपयोग|वापर|Uso|Usage|Nutzung
Assistants|सहायक|सहाय्यक|Asistentes|Assistants|Assistenten
System|सिस्टम|प्रणाली|Sistema|Système|System
Quick|त्वरित|झटपट|Rápido|Rapide|Schnell
Tasks|प्रक्रियाएँ|प्रक्रिया|Procesos|Processus|Prozesse
Drives|ड्राइव|ड्राइव्ह|Unidades|Lecteurs|Laufwerke
Units|इकाइयाँ|एकके|Unidades|Unités|Einheiten
Convert|बदलें|रूपांतर|Convertir|Convertir|Umwandeln
Files|फ़ाइलें|फाइल्स|Archivos|Fichiers|Dateien
Banner|बैनर|बॅनर|Cartel|Bannière|Banner
Business|कारोबार|व्यवसाय|Negocio|Activité|Geschäft
Settings|सेटिंग्स|सेटिंग्ज|Ajustes|Réglages|Einstellungen
Colours|रंग|रंग|Colores|Couleurs|Farben
Shape|आकार|आकार|Forma|Forme|Form
Behaviour|व्यवहार|वर्तन|Comportamiento|Comportement|Verhalten
Tabs|टैब|टॅब|Pestañas|Onglets|Reiter
Dock|डॉक|डॉक|Dock|Dock|Dock
Updates|अपडेट|अद्यतने|Actualizaciones|Mises à jour|Updates
Language|भाषा|भाषा|Idioma|Langue|Sprache
Still up?|अभी तक जागे हैं?|अजून जागे आहात?|¿Aún despierto?|Encore debout ?|Noch wach?
Good morning|सुप्रभात|शुभ सकाळ|Buenos días|Bonjour|Guten Morgen
Good afternoon|नमस्कार|शुभ दुपार|Buenas tardes|Bon après-midi|Guten Tag
Good evening|शुभ संध्या|शुभ संध्याकाळ|Buenas tardes|Bonsoir|Guten Abend
Good night|शुभ रात्रि|शुभ रात्री|Buenas noches|Bonne nuit|Gute Nacht
Now playing|अभी चल रहा है|आता वाजत आहे|Sonando|En lecture|Läuft gerade
Focus|ध्यान|एकाग्रता|Concentración|Concentration|Fokus
Break|विराम|विश्रांती|Descanso|Pause|Pause
Start|शुरू|सुरू|Iniciar|Démarrer|Start
Pause|रोकें|थांबवा|Pausa|Pause|Pause
Reset|रीसेट|रीसेट|Reiniciar|Réinitialiser|Zurücksetzen
Stop|बंद|थांबा|Parar|Arrêter|Stopp
Stopwatch|स्टॉपवॉच|स्टॉपवॉच|Cronómetro|Chronomètre|Stoppuhr
Water today|आज का पानी|आजचे पाणी|Agua de hoy|Eau du jour|Wasser heute
Last copied|आख़िरी कॉपी|शेवटची प्रत|Último copiado|Dernier copié|Zuletzt kopiert
This PC|यह PC|हा PC|Este PC|Ce PC|Dieser PC
Memory|मेमोरी|मेमरी|Memoria|Mémoire|Speicher
Disk|डिस्क|डिस्क|Disco|Disque|Datenträger
Lyrics|बोल|गीताचे बोल|Letra|Paroles|Liedtext
Volume|आवाज़|आवाज|Volumen|Volume|Lautstärke
Brightness|चमक|उजळपणा|Brillo|Luminosité|Helligkeit
On|चालू|चालू|Sí|Oui|An
Off|बंद|बंद|No|Non|Aus
Open|खोलें|उघडा|Abrir|Ouvrir|Öffnen
Copy|कॉपी|कॉपी|Copiar|Copier|Kopieren
All|सभी|सर्व|Todo|Tout|Alle
Text|टेक्स्ट|मजकूर|Texto|Texte|Text
Pictures|तस्वीरें|चित्रे|Imágenes|Images|Bilder
Refresh|ताज़ा करें|रिफ्रेश|Actualizar|Actualiser|Neu laden
Coming up|आने वाला|आगामी|Próximamente|À venir|Demnächst
Notifications|सूचनाएँ|सूचना|Notificaciones|Notifications|Benachrichtigungen
Popups on|पॉपअप चालू|पॉपअप चालू|Avisos activos|Fenêtres activées|Popups an
Popups off|पॉपअप बंद|पॉपअप बंद|Avisos inactivos|Fenêtres désactivées|Popups aus
Nothing new.|कुछ नया नहीं।|नवीन काही नाही.|Nada nuevo.|Rien de neuf.|Nichts Neues.
Sound muted|आवाज़ बंद|आवाज बंद|Sonido silenciado|Son coupé|Ton aus
Mic muted|माइक बंद|माइक बंद|Micrófono silenciado|Micro coupé|Mikro aus
Night lamp|रात का लैंप|रात्रीचा दिवा|Lámpara nocturna|Veilleuse|Nachtlampe
Night light|नाइट लाइट|नाईट लाइट|Luz nocturna|Éclairage nocturne|Nachtmodus
Screenshot|स्क्रीनशॉट|स्क्रीनशॉट|Captura|Capture|Bildschirmfoto
Project|प्रोजेक्ट|प्रोजेक्ट|Proyectar|Projeter|Projizieren
Theme|थीम|थीम|Tema|Thème|Design
Background|पृष्ठभूमि|पार्श्वभूमी|Fondo|Arrière-plan|Hintergrund
Buttons|बटन|बटणे|Botones|Boutons|Knöpfe
Tiles|टाइल|टाइल्स|Mosaicos|Tuiles|Kacheln
Font|फ़ॉन्ट|फॉन्ट|Fuente|Police|Schrift
Wallpaper|वॉलपेपर|वॉलपेपर|Fondo de pantalla|Fond d’écran|Hintergrundbild
Position|जगह|स्थान|Posición|Position|Position
Width|चौड़ाई|रुंदी|Ancho|Largeur|Breite
Height|ऊँचाई|उंची|Alto|Hauteur|Höhe
Corners|कोने|कोपरे|Esquinas|Coins|Ecken
Closed|बंद रूप|बंद रूप|Cerrada|Fermée|Geschlossen
Export|निर्यात|निर्यात|Exportar|Exporter|Exportieren
Restore|वापस लाएँ|पुनर्संचयित करा|Restaurar|Restaurer|Wiederherstellen
Pick a file|फ़ाइल चुनें|फाइल निवडा|Elige un archivo|Choisir un fichier|Datei wählen
Choose from this PC|इस PC से चुनें|या PC मधून निवडा|Elegir de este PC|Choisir sur ce PC|Von diesem PC wählen
Turn it into|इसमें बदलें|यात रूपांतर करा|Convertir en|Convertir en|Umwandeln in
Look now|अभी देखें|आता तपासा|Buscar ahora|Vérifier|Jetzt suchen
You have the newest.|आपके पास सबसे नया संस्करण है।|तुमच्याकडे नवीनतम आवृत्ती आहे.|Tienes la última.|Vous êtes à jour.|Alles aktuell.
`;
const dictionary=new Map();
function useLanguage(code){
  dictionary.clear();
  const column=LANGUAGES.findIndex(l=>l[0]===code);
  if(column>0)for(const line of WORDS.trim().split('\n')){const parts=line.split('|');if(parts[column]&&parts[column]!==parts[0])dictionary.set(parts[0],parts[column])}
  document.documentElement.lang=code;
}
const swap=node=>{
  if(node.nodeType===3){const key=node.nodeValue.trim(),to=dictionary.get(key);if(to)node.nodeValue=node.nodeValue.replace(key,to)}
  else if(node.nodeType===1){const to=dictionary.get(node.getAttribute('placeholder'));if(to)node.setAttribute('placeholder',to);node.childNodes.forEach(swap)}
};
new MutationObserver(changes=>{if(!dictionary.size)return;for(const c of changes){if(c.type==='characterData')swap(c.target);else c.addedNodes.forEach(swap)}})
  .observe(document.getElementById('island'),{childList:true,characterData:true,subtree:true});
