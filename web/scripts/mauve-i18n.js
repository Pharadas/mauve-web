/* ==========================================================================
   Mauve Shared Localization (EN / ES)
   Auto-detects ?lang=es|en, localStorage (mauve_lang_v1), or browser locale.
   Preserves user world names, player names, addresses, and console logs.
   ========================================================================== */
(function (global) {
  "use strict";

  const STORAGE_KEY = "mauve_lang_v1";

  // Exact English -> Spanish dictionary (normalized whitespace)
  const ES_EXACT = {
    // Page titles
    "Mauve — Free Minecraft Server Hosting (Java, Bedrock & Cross-Play)": "Mauve — Servidores de Minecraft gratis (Java, Bedrock y Cross-Play)",
    "Mauve Field Book — Live Minecraft Map, Cave Slicer & Far Horizon": "Mauve Field Book — Mapa en vivo, cuevas y horizonte lejano",
    "Mauve — Free Minecraft Worlds With Far Render Distance": "Mauve — Mundos de Minecraft gratis con gran distancia de renderizado",
    "Mauve — Free Zero-Queue Minecraft Worlds & Field Book": "Mauve — Mundos de Minecraft gratis sin colas y Field Book",
    "About Mauve — How Free Zero-Queue Minecraft Hosting Works": "Acerca de Mauve — Cómo funcionan los mundos gratis sin colas",
    "Contact Mauve — Support, Bug Reports, Abuse & Privacy Requests": "Contacto Mauve — Soporte, reportes de errores y privacidad",

    // Shared topbar, nav & footer
    "worlds": "mundos",
    "how it works": "cómo funciona",
    "about": "acerca de",
    "contact": "contacto",
    "privacy": "privacidad",
    "terms": "términos",
    "Worlds": "Mundos",
    "My Worlds": "Mis Mundos",
    "Public": "Públicos",
    "New World": "Nuevo Mundo",
    "How It Works": "Cómo Funciona",
    "About": "Acerca de",
    "Contact": "Contacto",
    "Privacy": "Privacidad",
    "Terms": "Términos",
    "Sign In": "Iniciar sesión",
    "Sign Up": "Crear cuenta",
    "Sign Out": "Cerrar sesión",
    "Account": "Cuenta",
    "Offline": "Sin conexión",
    "Advertisement": "Publicidad",
    "· Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.": "· No es un producto oficial de Minecraft. No está aprobado ni asociado con Mojang o Microsoft.",
    "Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.": "No es un producto oficial de Minecraft. No está aprobado ni asociado con Mojang o Microsoft.",

    // Theme & shared UI
    "Switch to Day Paper": "Cambiar a Papel de Día",
    "Switch to Night Paper": "Cambiar a Papel de Noche",
    "Switch Night or Day Paper": "Cambiar entre Papel de Noche y Día",
    "Switch Night / Day Paper": "Cambiar entre Papel de Noche y Día",
    "Switch theme": "Cambiar tema",
    "Day Paper": "Papel Día",
    "Night Paper": "Papel Noche",
    "Close": "Cerrar",
    "Cancel": "Cancelar",
    "Save": "Guardar",
    "Copy": "Copiar",
    "Copied!": "¡Copiado!",
    "Copy IP": "Copiar IP",
    "Copy URL": "Copiar URL",
    "Copy Invite": "Copiar invitación",
    "Preview": "Vista previa",
    "Dismiss": "Descartar",
    "Done": "Listo",
    "Got it": "Entendido",
    "Reload": "Recargar",
    "Clear": "Limpiar",
    "Remove": "Quitar",
    "Delete": "Eliminar",
    "Install": "Instalar",
    "Enable": "Activar",
    "Disable": "Desactivar",
    "Enabled": "Activado",
    "Disabled": "Desactivado",
    "Optional": "Opcional",
    "Loading...": "Cargando...",
    "Checking...": "Comprobando...",
    "Send": "Enviar",
    "Back": "Volver",
    "← Back": "← Volver",
    "← Worlds": "← Mundos",
    "← My Worlds": "← Mis Mundos",
    "Back to Worlds": "Volver a Mundos",
    "Next →": "Siguiente →",
    "← Prev": "← Anterior",

    // Feedback modal & onboarding (mauve-common.js)
    "Send Feedback": "Enviar Feedback",
    "Send feedback or report a bug": "Enviar feedback o reportar un error",
    "Close feedback dialog": "Cerrar ventana de feedback",
    "Report a bug, terrain glitch, or idea — screenshots welcome!": "Reporta un error, fallo de terreno o idea — ¡puedes adjuntar capturas!",
    "Bug": "Error",
    "Idea": "Idea",
    "Terrain": "Terreno",
    "Other": "Otro",
    "Feedback category": "Categoría de feedback",
    "What happened or what would you like to see?": "¿Qué pasó o qué te gustaría ver?",
    "Describe the issue or suggestion...": "Describe el problema o sugerencia...",
    "Screenshots (optional)": "Capturas (opcional)",
    "Click to pick images, drag & drop, or paste a screenshot": "Haz clic para elegir imágenes, arrastra o pega una captura",
    "Up to 3 images · PNG, JPEG, WebP, GIF": "Hasta 3 imágenes · PNG, JPEG, WebP, GIF",
    "Attach images": "Adjuntar imágenes",
    "Remove image": "Quitar imagen",
    "Contact (optional)": "Contacto (opcional)",
    "Discord / IGN / email": "Discord / usuario MC / correo",
    "Only if you want a reply": "Solo si quieres respuesta",
    "Thanks for the feedback!": "¡Gracias por tu feedback!",
    "Your note has been saved for the server owner to review.": "Tu mensaje se guardó para que el creador del servidor lo revise.",
    "Sending...": "Enviando...",
    "How Mauve works": "Cómo funciona Mauve",
    "Three steps — zero queues, zero mods.": "Tres pasos — sin colas, sin mods.",
    "1 · CREATE": "1 · CREA",
    "Pick & copy": "Elige y copia",
    "Choose Java or Bedrock. Copy your address.": "Elige Java o Bedrock. Copia tu dirección.",
    "2 · JOIN & PAIR": "2 · ENTRA Y VINCULA",
    "Pick player or scan QR": "Elige jugador o escanea QR",
    "Open your world's Field Book & pick your player, or scan the QR Map.": "Abre el Field Book de tu mundo y elige tu jugador, o escanea el mapa QR.",
    "3 · SEE FAR": "3 · VE MÁS LEJOS",
    "Slide to 64 chunks": "Desliza hasta 64 chunks",
    "Watch fog clear and explore your live map.": "Mira cómo se despeja la niebla y explora tu mapa en vivo.",
    "✓ Ready in seconds": "✓ Listo en segundos",
    "Close guide": "Cerrar guía",

    // Worlds Portal — First Visit & Hub
    "Free Minecraft worlds, powered by your browser": "Mundos de Minecraft gratis, impulsados por tu navegador",
    "Your browser tab generates the terrain while you play — so worlds are free, start in seconds with zero queues, and let you see up to 64 chunks. No mods or signup needed.": "Tu pestaña del navegador genera el terreno mientras juegas — así los mundos son gratis, inician en segundos sin colas y te dejan ver hasta 64 chunks. Sin mods ni registro.",
    "Create & join in Minecraft": "Crea y entra en Minecraft",
    "My World": "Mi Mundo",
    "● Wakes in ~15s": "● Despierta en ~15s",
    "Create a world and paste its address into Minecraft. Empty worlds sleep and wake on join.": "Crea un mundo y pega su dirección en Minecraft. Los mundos vacíos duermen y despiertan al entrar.",
    "You'll spawn on a cherry waiting island. Click Unlock Terrain on your world (or scan the QR / chat link) to enter.": "Aparecerás en una isla de espera de cerezos. Haz clic en Desbloquear Terreno en tu mundo (o escanea el QR / enlace del chat) para entrar.",
    "Keep the tab open to play": "Mantén la pestaña abierta",
    "Keep tab open": "Pestaña abierta",
    "Live render distance terrain preview": "Vista previa en vivo de distancia de renderizado",
    "Preview render distance": "Probar distancia de renderizado",
    "This tab builds your terrain live (up to 64 chunks) and shows a cave map. Close it and you safely pause on the island.": "Esta pestaña genera tu terreno en vivo (hasta 64 chunks) y muestra un mapa de cuevas. Si la cierras, pausas seguro en la isla.",
    "No mods needed": "Sin mods",
    "Works with vanilla Java (1.18–26.4+) and Bedrock.": "Funciona con Java normal (1.18–26.4+) y Bedrock.",
    "Closed the tab? Safe pause": "¿Cerraste la pestaña? Pausa segura",
    "Your character waits on the island with all items until you reopen it.": "Tu personaje espera en la isla con todos tus objetos hasta que la abras de nuevo.",
    "Free & yours to keep": "Gratis y siempre tuyo",
    "Worlds sleep at 0 MB when empty. Download a full .zip backup anytime.": "Los mundos duermen en 0 MB si están vacíos. Descarga un respaldo .zip completo cuando quieras.",
    "Create a free Minecraft world — no signup": "Crea un mundo de Minecraft gratis — sin registro",
    "Java, Bedrock, or cross-play in seconds. Your world sleeps when empty and wakes automatically when you join.": "Java, Bedrock o cross-play en segundos. Tu mundo duerme cuando está vacío y despierta automáticamente al entrar.",
    "1. Create": "1. Crea",
    "Pick Java, Bedrock, or both — get a custom address right away.": "Elige Java, Bedrock o ambos y obtén una dirección personalizada al instante.",
    "2. Join in Minecraft": "2. Entra en Minecraft",
    "Wakes in ~15s": "Despierta en ~15s",
    "Paste your address into Multiplayer and jump straight in.": "Pega tu dirección en Multijugador y entra directo.",
    "3. Open Field Book": "3. Abre el Field Book",
    "64-chunk view": "Vista de 64 chunks",
    "Click Field Book on your world to pick your player (or scan the held QR map) for far terrain & live map.": "Haz clic en Field Book en tu mundo para elegir tu jugador (o escanea el mapa QR) y generar terreno lejano y mapa en vivo.",
    "Browse Public Worlds": "Explorar Mundos Públicos",
    "Public Worlds": "Mundos Públicos",
    "Save your worlds across devices — Sign up (no email required).": "Guarda tus mundos en varios dispositivos — Crea una cuenta (sin correo).",
    "World limit reached (12/12). Delete an unused world to create another.": "Límite de mundos alcanzado (12/12). Elimina un mundo sin uso para crear otro.",
    "All": "Todos",
    "Private": "Privado",
    "Have a world recovery key?": "¿Tienes una clave de recuperación de mundo?",
    "Recover": "Recuperar",
    "World recovery key": "Clave de recuperación del mundo",
    "No private worlds yet": "Aún no tienes mundos privados",
    "No public worlds yet": "Aún no hay mundos públicos",
    "Switch the filter above to view your other worlds, or create a new one.": "Cambia el filtro de arriba para ver tus otros mundos o crea uno nuevo.",
    "Show All Worlds": "Ver todos los mundos",
    "Dismiss sync reminder": "Ocultar recordatorio",

    // Worlds Portal — Cards & Public Directory
    "Community worlds open to visit — copy an address and join.": "Mundos de la comunidad abiertos para visitar — copia la dirección y entra.",
    "New Public World": "Nuevo Mundo Público",
    "Online": "En línea",
    "Sleeping": "Durmiendo",
    "Starting...": "Iniciando...",
    "Preparing...": "Preparando...",
    "Most Active": "Más activos",
    "Newest": "Más recientes",
    "Name (A–Z)": "Nombre (A–Z)",
    "Search public worlds by name, terrain, or version... (/)": "Buscar mundos públicos por nombre, terreno o versión... (/)",
    "Clear search": "Limpiar búsqueda",
    "Clear Search & Filters": "Limpiar búsqueda y filtros",
    "No matching public worlds": "No se encontraron mundos públicos",
    "Try a different search or filter, or publish one of your worlds by setting Directory to Public (listed).": "Prueba otra búsqueda o filtro, o publica uno de tus mundos cambiando Directorio a Público (listado).",
    "Connect": "Conectar",
    "Join to wake": "Entra para despertar",
    "Add to Bedrock": "Añadir a Bedrock",
    "Settings": "Ajustes",
    "Backups": "Respaldos",
    "Plugins": "Plugins",
    "Add-Ons": "Add-Ons",
    "Console": "Consola",
    "Manage": "Administrar",
    "Sleep": "Dormir",
    "Start": "Iniciar",
    "Start World": "Iniciar Mundo",
    "Wake World": "Despertar Mundo",
    "Recovery Key": "Clave de recuperación",
    "Restore ownership on another browser without an account": "Recupera la propiedad en otro navegador sin cuenta",
    "Pick a player to generate this world for & open the live map": "Elige un jugador para generar este mundo y abrir el mapa en vivo",
    "Join this world in Minecraft to wake it automatically": "Entra a este mundo en Minecraft para despertarlo automáticamente",
    "More actions": "Más acciones",
    "Archived": "Archivado",
    "Yours": "Tuyo",

    // Worlds Portal — Create / Edit Workbench
    "Live preview": "Vista previa",
    "SETTINGS": "AJUSTES",
    "NEW WORLD": "NUEVO MUNDO",
    "World Settings": "Ajustes del Mundo",
    "Create a New World": "Crear un Mundo Nuevo",
    "Saves live if online.": "Se guarda en vivo si está encendido.",
    "Ready in seconds — wakes automatically when you join.": "Listo en segundos — despierta automáticamente cuando entras.",
    "Name & Address": "Nombre y Dirección",
    "World Name": "Nombre del Mundo",
    "World name": "Nombre del mundo",
    "Join Address": "Dirección para Entrar",
    "Custom world address prefix": "Prefijo personalizado de dirección",
    "Reroll": "Aleatorio",
    "Generate a random available address": "Generar una dirección disponible al azar",
    "WORLD": "MUNDO",
    "My Survival World": "Mi Mundo Supervivencia",
    "Dedicated port allocated on create": "Puerto dedicado asignado al crear",
    "Custom Rules": "Reglas Personalizadas",
    "Create World →": "Crear Mundo →",
    "Save Settings": "Guardar Ajustes",
    "Save Changes": "Guardar Cambios",
    "Wakes automatically on join · Saved in this browser": "Despierta automáticamente al entrar · Guardado en este navegador",
    "Wakes automatically on join · Synced to your account": "Despierta automáticamente al entrar · Sincronizado con tu cuenta",
    "Edition": "Edición",
    "PC / Mac / Linux": "PC / Mac / Linux",
    "Phone / Console / Windows": "Celular / Consola / Windows",
    "Java + Bedrock": "Java + Bedrock",
    "Play together": "Jueguen juntos",
    "Java only": "Solo Java",
    "Minecraft Version": "Versión de Minecraft",
    "Instant": "Al instante",
    "Cached": "En caché",
    "Stable": "Estable",
    "Preview": "Preview",
    "Custom": "Personalizada",
    "Enter a 3–4 part Bedrock version number.": "Ingresa una versión de Bedrock de 3–4 partes.",
    "Bedrock Cross-Play": "Cross-Play con Bedrock",
    "Gamemode": "Modo de juego",
    "Survival": "Supervivencia",
    "Creative": "Creativo",
    "Adventure": "Aventura",
    "Difficulty": "Dificultad",
    "Peaceful": "Pacífico",
    "Easy": "Fácil",
    "Normal": "Normal",
    "Hard": "Difícil",
    "Hardcore": "Extremo (Hardcore)",
    "Terrain": "Terreno",
    "Terrain Type": "Tipo de Terreno",
    "Terrain Datapack": "Paquete de Terreno",
    "Vanilla": "Vanilla",
    "Directory": "Directorio",
    "Private (link only)": "Privado (solo con enlace)",
    "Public (listed)": "Público (en directorio)",
    "Short Description": "Descripción corta",
    "Who can join": "Quién puede entrar",
    "Anyone with address": "Cualquiera con la dirección",
    "Allowlist only": "Solo lista blanca",
    "Allowlisted usernames (comma-separated)": "Usuarios permitidos (separados por coma)",
    "Advanced Options": "Opciones Avanzadas",
    "Popular Tweaks": "Ajustes Populares",
    "World Gen": "Generación del Mundo",
    "Server & Technical": "Servidor y Técnico",
    "Keep Inventory": "Conservar inventario",
    "PvP": "PvP",
    "1-Player Sleep": "Dormir con 1 jugador",
    "Mob Griefing": "Daño de mobs a bloques",
    "Phantoms": "Phantoms",
    "World Border": "Borde del mundo",
    "Seed": "Semilla (Seed)",
    "Random": "Aleatoria",
    "Generate Structures": "Generar estructuras",
    "Nether Portals": "Portales del Nether",
    "Max Players": "Jugadores máximos",
    "Default View Distance": "Distancia de vista por defecto",
    "Sets the starting view distance. Java players can raise it live up to 64 chunks inside Field Book.": "Define la vista inicial. Los jugadores de Java pueden subirla en vivo hasta 64 chunks desde el Field Book.",
    "Offline Mode": "Modo Offline (no premium)",
    "Offline Mode (online-mode=false)": "Modo Offline (online-mode=false)",
    "Server List Subtitle": "Subtítulo en lista de servidores",
    "More Gameplay Rules": "Más reglas de juego",
    "Reset settings to defaults": "Restablecer ajustes por defecto",
    "Sleep to Apply": "Dormir para aplicar",
    "Restart world to apply.": "Reinicia el mundo para aplicar.",
    "Add-on changes apply after your world restarts.": "Los cambios de add-ons se aplican al reiniciar el mundo.",
    "Browse & 1-Click Install": "Explorar e instalar en 1 clic",
    "Search verified plugins on Modrinth or Hangar.": "Busca plugins verificados en Modrinth o Hangar.",
    "No plugins installed yet. Drop a": "Sin plugins instalados aún. Arrastra un",
    "No add-ons installed yet. Drop a": "Sin add-ons instalados aún. Arrastra un",
    "Warn+": "Avisos+",
    "Errors": "Errores",
    "Download": "Descargar",
    "Restore": "Restaurar",
    "Summary": "Resumen",

    // Worlds Portal — Connect Handoff
    "Select a World": "Selecciona un Mundo",
    "Wakes automatically on join": "Despierta automáticamente al entrar",
    "Ready to play — follow the 2 steps below.": "Listo para jugar — sigue los 2 pasos de abajo.",
    "Join in Minecraft": "Entra en Minecraft",
    "Address": "Dirección",
    "Port": "Puerto",
    "(default)": "(por defecto)",
    "Bedrock Address": "Dirección Bedrock",
    "Phone, Console, or Windows Bedrock.": "Celular, Consola o Windows Bedrock.",
    "Sleeping · join to wake": "Durmiendo · entra para despertar",
    "Can't connect? Fallback IP ▸": "¿No puedes conectar? IP alternativa ▸",
    "Hide Fallback IP ▾": "Ocultar IP alternativa ▾",
    "Open Field Book": "Abrir Field Book",
    "Once you join in Minecraft, open Field Book to": "Cuando entres en Minecraft, abre el Field Book para",
    "pick a player to generate the world for": "elegir un jugador para generar su terreno",
    "(or scan the held": "(o escanea el",
    "QR Map": "Mapa QR",
    "Held QR Map": "Mapa QR en mano",
    ") — unlocking": ") — activando",
    "64-chunk distant terrain": "terreno lejano de 64 chunks",
    "& the live cave map.": "y el mapa de cuevas en vivo.",
    "Open Field Book →": "Abrir Field Book →",
    "Unlock Terrain": "Desbloquear Terreno",
    "Unlock Terrain →": "Desbloquear Terreno →",
    "Share with Friends": "Compartir con Amigos",
    "Ready-to-paste invite with address & Field Book player-picker link": "Invitación lista para pegar con dirección y enlace al Field Book",
    "Manage world:": "Administrar mundo:",

    // Backups & Auth Modals (worlds.html)
    "World Backups": "Respaldos del Mundo",
    "Automatic daily snapshots + one-click restore": "Copias diarias automáticas + restauración en un clic",
    "Automatic Backups": "Respaldos Automáticos",
    "Daily · Keep 7": "Diario · Guardar 7",
    "Schedule": "Frecuencia",
    "Daily (Every 24h)": "Diario (Cada 24h)",
    "Every 12 Hours": "Cada 12 horas",
    "Every 6 Hours": "Cada 6 horas",
    "Weekly (Every 7 days)": "Semanal (Cada 7 días)",
    "Off (Manual Only)": "Desactivado (Solo manual)",
    "Keep Last": "Conservar últimos",
    "Backups run automatically even while your world is sleeping, skipping days with no changes.": "Los respaldos corren solos incluso si tu mundo duerme, saltando días sin cambios.",
    "Create Snapshot Now": "Crear Respaldo Ahora",
    "Backup Now": "Respaldar Ahora",
    "Saved Snapshots": "Respaldos Guardados",
    "Download Current .zip": "Descargar .zip actual",
    "Loading backups...": "Cargando respaldos...",
    "Optional label (e.g. Before Ender Dragon fight)": "Etiqueta opcional (ej. Antes del Dragón)",
    "Daily Auto": "Auto diario",
    "Manual": "Manual",
    "Username & password · no email required": "Usuario y contraseña · sin correo",
    "Reset": "Restablecer",
    "Username": "Usuario",
    "Password": "Contraseña",
    "Your username": "Tu usuario",
    "Your password": "Tu contraseña",
    "Forgot password? Use Recovery Code": "¿Olvidaste tu contraseña? Usa tu Código de Recuperación",
    "Confirm Password": "Confirmar Contraseña",
    "Repeat password": "Repite la contraseña",
    "3–24 chars (letters, numbers, _ . -)": "3–24 caracteres (letras, números, _ . -)",
    "At least 8 characters": "Mínimo 8 caracteres",
    "No email needed — we'll give you a one-time recovery code to save. Any worlds in this browser will attach automatically.": "No pedimos correo — te daremos un código único de recuperación. Los mundos en este navegador se vincularán solos.",
    "Create Account": "Crear Cuenta",
    "Recovery Code": "Código de Recuperación",
    "New Password": "Nueva Contraseña",
    "Confirm New Password": "Confirmar Nueva Contraseña",
    "Repeat new password": "Repite la nueva contraseña",
    "Reset Password & Sign In": "Cambiar Contraseña y Entrar",
    "Your One-Time Recovery Code": "Tu Código Único de Recuperación",
    "Copy Recovery Code": "Copiar Código",
    "Save this code somewhere safe!": "¡Guarda este código en un lugar seguro!",
    "Since Mauve doesn't collect emails, this code is the only way to reset your password if you forget it. It won't be shown again.": "Como Mauve no pide correo, este código es la única forma de recuperar tu contraseña si la olvidas. No volverá a mostrarse.",
    "I Saved My Code — Continue": "Guardé mi código — Continuar",
    "Change Password": "Cambiar Contraseña",
    "Current password": "Contraseña actual",
    "New password (8+ chars)": "Nueva contraseña (8+ caracteres)",
    "Confirm new password": "Confirmar nueva contraseña",
    "Confirm current password": "Confirma tu contraseña actual",
    "Update Password": "Actualizar Contraseña",
    "Generate New Recovery Code": "Generar Nuevo Código de Recuperación",
    "Replaces your previous recovery code immediately.": "Reemplaza tu código anterior al instante.",
    "Generate New Code": "Generar Nuevo Código",

    // Field Book (index.html)
    "Loading world...": "Cargando mundo...",
    "Switching world...": "Cambiando de mundo...",
    "Pick a player": "Elige un jugador",
    "Pick Player": "Elegir Jugador",
    "Choose who to generate this world for.": "Elige para quién generar el terreno de este mundo.",
    "Choose who to unlock terrain for.": "Elige para quién desbloquear el terreno.",
    "Checking who's online...": "Revisando quién está conectado...",
    "Looking for players currently in this world.": "Buscando jugadores conectados en este mundo.",
    "Just explore the map": "Solo explorar el mapa",
    "Not linked": "Sin vincular",
    "loading...": "cargando...",
    "Switch": "Cambiar",
    "Generate": "Generar",
    "Has tab": "Ya tiene pestaña",
    "This tab": "Esta pestaña",
    "Paired (this tab)": "Vinculado (esta pestaña)",
    "Already live · Has tab": "Ya activo · Tiene pestaña",
    "In-game · needs terrain": "En el juego · necesita terreno",
    "Waiting in lobby · needs terrain": "Esperando en el lobby · necesita terreno",
    "Starting…": "Iniciando…",
    "privacy policy": "privacidad",
    "terms of service": "términos de servicio",
    "Waiting in lobby": "Esperando en el lobby",
    "Everyone online already has a Field Book tab": "Todos los jugadores conectados ya tienen su pestaña de Field Book",
    "No one is in-game yet": "Aún no hay nadie dentro del juego",
    "Listening for players…": "Esperando jugadores…",
    "Not listed yet? Join in Minecraft:": "¿Aún no apareces? Entra en Minecraft:",
    "This world is private": "Este mundo es privado",
    "Private world": "Mundo privado",
    "Join in Minecraft and scan the in-game QR Map to link.": "Entra en Minecraft y escanea el mapa QR en tu mano para vincular.",
    "Join in Minecraft and scan the in-game QR Map to link your Field Book.": "Entra en Minecraft y escanea el mapa QR en tu mano para vincular tu Field Book.",
    "Join in Minecraft and your name will appear here automatically.": "Entra en Minecraft y tu nombre aparecerá aquí automáticamente.",
    "Join in Minecraft · hold the QR Map": "Entra en Minecraft · sostén el mapa QR",
    "SCAN QR MAP OR TAP YOUR NAME": "ESCANEA EL QR O TOCA TU NOMBRE",
    "Field Book Settings": "Ajustes del Field Book",
    "Mod active": "Mod activo",
    "Worker Threads": "Hilos de generación",
    "Phone Field Book": "Field Book en celular",
    "Pause Field Book": "Pausar Field Book",
    "Resume Field Book": "Reanudar Field Book",
    "⏸ Field Book paused — Minecraft is waiting": "⏸ Field Book pausado — Minecraft está esperando",
    "Paused": "Pausado",
    "Resume": "Reanudar",
    "Render Distance": "Distancia de renderizado",
    "↻ Replay demo": "↻ Repetir demo",
    "Pick a player to unlock": "Elige un jugador para activar",
    "(change in World Settings)": "(cambiar en Ajustes del Mundo)",
    "Overworld": "Overworld",
    "Nether": "Nether",
    "End": "End",
    "Center": "Centrar",
    "Follow": "Seguir",
    "+ Pin": "+ Marcador",
    "Drop Waypoint": "Poner Marcador",
    "Pick on map": "Elegir en el mapa",
    "Drop Pin": "Guardar",
    "e.g. Base, Portal...": "ej. Base, Portal...",
    "Layers ▾": "Capas ▾",
    "Map Layers": "Capas del Mapa",
    "Fog of War": "Niebla de exploración",
    "Fog Drift": "Niebla animada",
    "Chunk Grid": "Cuadrícula de chunks",
    "Structures": "Estructuras",
    "Mobs": "Mobs",
    "Hostile": "Hostiles",
    "Passive": "Pasivos",
    "Villagers": "Aldeanos",
    "Move Active Area": "Mover Zona Activa",
    "Surface": "Superficie",
    "My Y": "Mi Y",
    "Drag to pan · Scroll or +/− to zoom": "Arrastra para mover · Rueda o +/− para zoom",
    "Live scan": "Escaneo en vivo",
    "Unlocks up to 64 ch + live hotbar": "Hasta 64 chunks de terreno + barra rápida en vivo",
    "Preview recipes while waiting": "Explora recetas mientras esperas",
    "Item Inspector": "Inspector de Objetos",
    "Chests": "Cofres",
    "Live Hand": "En Mano",
    "Live": "En vivo",
    "Glow ready": "Brillo listo",
    "Join to glow": "Entra para resaltar",
    "Map only": "Solo mapa",
    "Scan": "Escanear",
    "Barrels": "Barriles",
    "Shulkers": "Shulkers",
    "Same Dim": "Misma Dim.",
    "Glow": "Brillar",
    "Glowing chest...": "Resaltando cofre...",
    "Open chest to clear": "Abre el cofre para quitar",
    "Join in-game to search chests.": "Entra al juego para buscar en cofres.",
    "Tap a chest to glow it in-game.": "Toca un cofre para resaltarlo en el juego.",
    "No player containers found yet": "Aún no se han encontrado cofres",
    "Search items, enchants, chests... (/)": "Buscar objetos, encantamientos, cofres... (/)",
    "Hold an item in-game or quick-inspect below:": "Sostén un objeto en el juego o explora uno abajo:",
    "Food": "Hambre",
    "Durability:": "Durabilidad:",
    "Anvil cost:": "Costo de yunque:",
    "Harvest Tier": "Nivel de minado",
    "Effects": "Efectos",
    "How to Obtain:": "Cómo conseguir:",
    "Loading recipe…": "Cargando receta…",
    "Recipe unavailable while offline.": "Receta no disponible sin conexión.",
    "World sleeping": "Mundo durmiendo",
    "Take Over Here": "Usar esta pestaña",
    "Already Open": "Ya abierto",
    "Taken Over": "Abierto en otra pestaña",
    "QR unavailable": "QR no disponible",

    // How It Works (home.html)
    "Free Minecraft worlds. See for miles.": "Mundos de Minecraft gratis. Ve hasta el horizonte.",
    "Free Minecraft worlds, powered by your browser.": "Mundos de Minecraft gratis, impulsados por tu navegador.",
    "Launch a Java or Bedrock world in seconds. Open your world's Field Book to unlock far render distance and a live map.": "Crea un mundo Java o Bedrock en segundos. Abre el Field Book de tu mundo para generar terreno lejano y ver el mapa en vivo.",
    "Create a World →": "Crear un Mundo →",
    "Java, Bedrock & Cross-Play": "Java, Bedrock y Cross-Play",
    "Wakes on join": "Despierta al entrar",
    "Export .zip anytime": "Descarga tu .zip cuando quieras",
    "Field Book · Paired": "Field Book · Vinculado",
    "Field Book · Keep tab open": "Field Book · Pestaña abierta",
    "Interactive render distance horizon preview": "Vista previa interactiva de distancia de renderizado",
    "Replay horizon demo": "Repetir demostración de horizonte",
    "↻ Replay": "↻ Repetir",
    "Three steps to play": "Tres pasos para jugar",
    "Instant world, no signup": "Mundo al instante, sin registro",
    "Pick Java, Bedrock, or Both and copy your address.": "Elige Java, Bedrock o Ambos y copia tu dirección.",
    "2 · JOIN": "2 · ENTRA",
    "Awake": "Despierto",
    "Connect in Minecraft": "Conéctate en Minecraft",
    "Sleeps when empty, wakes automatically on join.": "Duerme cuando está vacío y despierta solo al entrar.",
    "Spawn on the waiting island": "Aparece en la isla de espera",
    "Join in Minecraft to wake your world. You'll spawn on a cherry island holding a QR map.": "Entra en Minecraft para despertar tu mundo. Aparecerás en una isla de cerezos con un mapa QR en mano.",
    "3 · PAIR FIELD BOOK": "3 · ABRE FIELD BOOK",
    "3 · KEEP TAB OPEN": "3 · DEJA LA PESTAÑA ABIERTA",
    "Open your world's Field Book": "Abre el Field Book de tu mundo",
    "Open Field Book & keep it open": "Abre el Field Book y déjalo abierto",
    "Pick your player or scan the in-game QR Map to unlock 64ch + live map.": "Elige tu jugador o escanea el mapa QR en el juego para activar 64 chunks y el mapa en vivo.",
    "Pick your player (or scan the QR / chat link) to enter. The tab builds terrain live — close it and you safely pause on the island.": "Elige tu jugador (o escanea el QR / enlace del chat) para entrar. La pestaña genera terreno en vivo — si la cierras, pausas seguro en la isla.",
    "Inside the Field Book": "Dentro del Field Book",
    "Live Map & Cave Slice": "Mapa en vivo y corte de cuevas",
    "Overworld, Nether & End — slice cleanly from sky to bedrock.": "Overworld, Nether y End — explora capa por capa desde el cielo hasta bedrock.",
    "Far Horizon (up to 64 ch)": "Horizonte lejano (hasta 64 ch)",
    "Real 1:1 vanilla chunks streamed from your tab — zero mods.": "Chunks vanilla 1:1 reales generados desde tu pestaña — sin mods.",
    "Chest & Recipe Finder": "Buscador de cofres y recetas",
    "Search opened chests with in-game glow & check crafting recipes.": "Busca objetos en cofres con brillo en el juego y revisa recetas de crafteo.",
    "PC / Mac / Linux · 1.18–26.4+ · :25565": "PC / Mac / Linux · 1.18–26.4+ · :25565",
    "Phone / Console / Win · Native BDS · :19132": "Celular / Consola / Win · BDS Nativo · :19132",
    "Cross-Play": "Cross-Play",
    "Play together · up to 26.3 · Shared address": "Jueguen juntos · hasta 26.3 · Dirección compartida",
    "Quick answers": "Preguntas rápidas",
    "How it works under the hood →": "Cómo funciona por dentro →",
    "Is Mauve really free with no queues?": "¿Mauve realmente es gratis y sin colas?",
    "Yes. Your paired Field Book tab handles the heavy terrain work and empty worlds sleep at 0 MB, so servers start instantly with no queues or credit cards. Light ads cover hosting costs.": "Sí. Tu pestaña de Field Book hace el trabajo pesado de generar terreno y los mundos vacíos duermen en 0 MB, así los servidores arrancan al instante sin colas ni tarjeta. Anuncios ligeros cubren el hosting.",
    "What happens if I close the Field Book tab?": "¿Qué pasa si cierro la pestaña del Field Book?",
    "You safely pause back on the cherry waiting island with your location and items saved. Reopen your world's Field Book tab anytime to jump right back in.": "Pausas de forma segura en la isla de espera de cerezos con tu ubicación y objetos guardados. Vuelve a abrir el Field Book de tu mundo cuando quieras para continuar.",
    'Why does my world show "Sleeping"?': '¿Por qué mi mundo dice "Durmiendo"?',
    "After 15 minutes with no players, your world saves and naps to keep hosting free. Just join your": "Después de 15 minutos sin jugadores, tu mundo se guarda y duerme para mantener el servicio gratis. Solo entra a tu dirección",
    "address in Minecraft and it wakes automatically in seconds.": "en Minecraft y despertará solo en segundos.",
    "Can I keep my worlds across devices or download them?": "¿Puedo guardar mis mundos en otros dispositivos o descargarlos?",
    "Always. Save your Recovery Key or create an optional username-and-password account (no email required), and export a full": "Siempre. Guarda tu clave de recuperación o crea una cuenta opcional de usuario y contraseña (sin correo), y descarga una copia completa",
    "save anytime.": "cuando quieras.",
    "Do I need to install any mods?": "¿Necesito instalar algún mod?",
    "Zero client mods required — join with regular vanilla Java or Bedrock, then open your world's Field Book and pick your player (or scan the in-game QR Map).": "No necesitas ningún mod — entra con Java o Bedrock normal, luego abre el Field Book de tu mundo y elige tu jugador (o escanea el mapa QR en el juego).",

    // About (about.html)
    "How Mauve works under the hood": "Cómo funciona Mauve por dentro",
    "Starting a survival world with friends shouldn't take monthly bills, 20-minute queues, or launcher mods.": "Empezar un mundo survival con amigos no debería costar mensualidades, colas de 20 minutos ni mods.",
    "Your Browser": "Tu Navegador",
    "Field Book Tab": "Pestaña de Field Book",
    "Generates unexplored terrain": "Genera terreno sin explorar",
    "Renders live map & cave slice": "Dibuja el mapa en vivo y cuevas",
    "Uses spare tab CPU safely": "Usa CPU libre de la pestaña de forma segura",
    "Seed & coords": "Semilla y coords",
    "1:1 verified chunks": "Chunks 1:1 verificados",
    "Mauve Server": "Servidor Mauve",
    "Authoritative Host": "Host autoritativo",
    "Runs gameplay, mobs & redstone": "Ejecuta gameplay, mobs y redstone",
    "Verifies every uploaded chunk": "Verifica cada chunk subido",
    "World saves & daily .zip backups": "Guardado del mundo y respaldos .zip diarios",
    "Generating brand-new terrain is Minecraft's biggest CPU spike. Splitting that job cleanly lets Mauve host free, instant worlds with wide horizons.": "Generar terreno nuevo es el mayor pico de CPU de Minecraft. Dividir ese trabajo permite ofrecer mundos gratis, instantáneos y con horizontes amplios.",
    "How Mauve stays free": "Cómo se mantiene gratis Mauve",
    "Browser shares terrain work": "El navegador comparte la generación",
    "Unexplored chunks generate on your device so servers stay fast and queue-free.": "Los chunks nuevos se generan en tu dispositivo para que los servidores sean rápidos y sin colas.",
    "Worlds sleep when empty": "Los mundos duermen si están vacíos",
    "Idle worlds save and rest at 0 MB RAM, then wake automatically when anyone joins.": "Los mundos inactivos se guardan y descansan en 0 MB de RAM, y despiertan solos al entrar.",
    "Light ads, zero paywalls": "Anuncios ligeros, cero muros de pago",
    "Non-intrusive ads cover bare-metal costs. Export full .zip saves anytime — no lock-in.": "Anuncios discretos cubren los servidores. Descarga tu mundo completo en .zip cuando quieras.",
    "✎ Under the hood (technical details)": "✎ Detalles técnicos",
    "Sandboxed Rust WebAssembly:": "Rust WebAssembly en sandbox:",
    "Zero-trust verification:": "Verificación sin confianza previa:",
    "Every browser chunk passes schema validation, canonical SHA-256 checks, and anti-poisoning bounds checks before reaching players.": "Cada chunk del navegador pasa validación de esquema, SHA-256 canónico y límites anti-alteración antes de llegar a los jugadores.",
    "Lean persistence & privacy:": "Almacenamiento ligero y privacidad:",
    "Built by David Ramirez (Pharadas)": "Creado por David Ramirez (Pharadas)",
    "An independent clean-room Minecraft worldgen & systems project across Paper, Fabric, and Mojang Bedrock.": "Proyecto independiente de generación de mundos y sistemas para Paper, Fabric y Mojang Bedrock.",
    "Contact Page": "Ir a Contacto",
    "Open Worlds →": "Abrir Mundos →",

    // Contact (contact.html)
    "Contact Mauve": "Contactar a Mauve",
    "Report a bug with screenshots, ask for world help, or email us directly — we read every message.": "Reporta un error con capturas, pide ayuda con un mundo o escríbenos por correo — leemos todos los mensajes.",
    "Send Screenshot / Bug": "Enviar Captura / Error",
    "Spot a terrain quirk, Field Book glitch, or Bedrock issue? Paste or attach up to 3 screenshots right here.": "¿Viste un error de terreno, fallo en el Field Book o problema en Bedrock? Pega o adjunta hasta 3 capturas aquí.",
    "Open Feedback Form": "Abrir Formulario de Feedback",
    "Direct Email": "Correo Directo",
    "For world recovery, account questions, or compliance requests. Replies in 1–3 business days.": "Para recuperación de mundos, dudas de cuenta o solicitudes. Respondemos en 1–3 días hábiles.",
    "Abuse, Safety & DMCA": "Abuso, Seguridad y DMCA",
    "Flag an inappropriate public world or copyright issue by emailing": "Reporta un mundo público inapropiado o problema de derechos escribiendo a",
    "with the world address and subject": "con la dirección del mundo y asunto",
    "Terms of Service": "Términos de Servicio",
    "Privacy & Data Deletion": "Privacidad y Eliminación de Datos",
    "Delete any owned world anytime in My Worlds, or email": "Elimina cualquier mundo propio en Mis Mundos, o escribe a",
    "with subject": "con el asunto",
    "to remove an account or feedback posts. See our": "para eliminar una cuenta o reportes. Consulta nuestra",
    "Privacy Policy": "Política de Privacidad",
    "What helps us fix issues faster": "Qué nos ayuda a resolver más rápido",
    "World address:": "Dirección del mundo:",
    "e.g.": "ej.",
    "(never share your Recovery Key or password).": "(nunca compartas tu clave de recuperación ni contraseña).",
    "Edition & version:": "Edición y versión:",
    "Java, Native Bedrock (device), or Cross-Play.": "Java, Bedrock Nativo (dispositivo) o Cross-Play.",
    "Error text:": "Texto del error:",
    "Exact disconnect or warning message shown in Minecraft or the Field Book.": "Mensaje exacto de desconexión o aviso en Minecraft o en el Field Book.",
    "Terrain bugs:": "Errores de terreno:",
    "Console & Logs": "Consola y registros",
    "Sleep World": "Dormir Mundo",
    "Copy Recovery Key": "Copiar clave de recuperación",
    "Delete World": "Eliminar Mundo",
    "Copy server address": "Copiar dirección del servidor",
    "Copy Bedrock server address": "Copiar dirección Bedrock",
    "Copy shared Java & Bedrock address": "Copiar dirección Java y Bedrock",
    "Backups & restore": "Respaldos y restauración",
    "Approximate": "Coordenadas aproximadas",
    "coordinates and dimension (Overworld, Nether, or End).": "y dimensión (Overworld, Nether o End)."
  };

  // Regex patterns for parameterized dynamic strings
  const ES_PATTERNS = [
    [/^(\d+)\s*chunks?$/i, "$1 chunks"],
    [/^(\d+)-chunk view$/i, "vista de $1 chunks"],
    [/^(\d+)\s+plugins?$/i, (_, n) => n === "1" ? "1 plugin" : `${n} plugins`],
    [/^(\d+)\s+add-ons?$/i, (_, n) => n === "1" ? "1 add-on" : `${n} add-ons`],
    [/^Preparing\s+(.+)$/i, "Preparando $1"],
    [/^Queued\s+#(\d+)\s*\(~(\d+s)\)$/i, "En cola #$1 (~$2)"],
    [/^(\d+)\s*ch\s*\(game:\s*(\d+)\)$/i, "$1 ch (juego: $2)"],
    [/^Game\s+(\d+)$/i, "Juego $1"],
    [/^In-game cap:\s*(\d+)\s*ch\s*·\s*Raise Video Settings\s*→\s*Render Distance$/i, "Límite en juego: $1 ch · Sube Video → Distancia de renderizado"],
    [/^World view:\s*(\d+)\s*chunks$/i, "Vista del mundo: $1 chunks"],
    [/^(\d+)\s*threads?$/i, (_, n) => n === "1" ? "1 hilo" : `${n} hilos`],
    [/^(\d+)\s*\/\s*(\d+)\s*worlds(?:\s*synced)?$/i, (m, a, b) => m.includes("synced") ? `${a} / ${b} mundos sincronizados` : `${a} / ${b} mundos`],
    [/^(\d+)\s*\/\s*(\d+)\s*attached(?:\s*·\s*(\d+)\s*total left)?$/i, (_, a, b, c) => c ? `${a} / ${b} adjuntas · ${c} restantes` : `${a} / ${b} adjuntas`],
    [/^Up to (\d+) images this post\s*·\s*(\d+\/\d+)\s*total left$/i, "Hasta $1 imágenes aquí · $2 restantes"],
    [/^Page:\s*(.+)$/i, "Página: $1"],
    [/^Both$/i, "Ambos"],
    [/^(\d+)\s*\/\s*(\d+)\s*manual$/i, "$1 / $2 manuales"],
    [/^(\d+)\s*online$/i, "$1 en línea"],
    [/^(\d+)\s*players?$/i, (_, n) => n === "1" ? "1 jugador" : `${n} jugadores`],
    [/^Online\s*·\s*(\d+\/\d+)$/i, "En línea · $1"],
    [/^Showing\s+(\d+)\s+of\s+(\d+)\s+public worlds$/i, "Mostrando $1 de $2 mundos públicos"],
    [/^All\s*\((\d+)\)$/i, "Todos ($1)"],
    [/^Private\s*\((\d+)\)$/i, "Privados ($1)"],
    [/^Public\s*\((\d+)\)$/i, "Públicos ($1)"],
    [/^All Mine\s*\((\d+)\)$/i, "Todos ($1)"],
    [/^My Public\s*\((\d+)\)$/i, "Públicos ($1)"],
    [/^Choose who to generate (.+) for\.?$/i, "Elige para quién generar $1."],
    [/^(.+?)\s*·\s*(\d+)\s*online$/i, "$1 · $2 en línea"],
    [/^(.+?)\s*·\s*Live$/i, "$1 · En vivo"],
    [/^(.+?)\s*·\s*Join in MC$/i, "$1 · Entra en MC"],
    [/^Day\s+(\d+)\s*·\s*(.+)$/i, "Día $1 · $2"],
    [/^Glowing in-game\s*·\s*(\d+s)\s*·\s*open to clear$/i, "Brillando en el juego · $1 · abre para quitar"],
    [/^(\d+)\s*chests?\s*·\s*tap to glow(?: in-game)?$/i, (_, n) => n === "1" ? "1 cofre · toca para resaltar" : `${n} cofres · toca para resaltar`],
    [/^Glow Top\s*(\d+)$/i, "Resaltar Top $1"],
    [/^Sketching map\s*\((\d+)\)\.\.\.$/i, "Dibujando mapa ($1)..."],
    [/^Sea\s+(-?\d+)$/i, "Mar $1"],
    [/^Caves\s+(-?\d+)$/i, "Cuevas $1"],
    [/^Deep\s+(-?\d+)$/i, "Profundo $1"],
    [/^Facing\s+([NSEW]+)(.*)$/i, "Mirando $1$2"],
    [/^Anvil cost:\s*(.+)$/i, "Costo yunque: $1"],
    [/^Save your (\d+) worlds? across devices — Sign up \(no email required\)\.?$/i, (_, n) => n === "1" ? "Guarda tu mundo en varios dispositivos — Crea cuenta (sin correo)." : `Guarda tus ${n} mundos en varios dispositivos — Crea cuenta (sin correo).`],
    [/^Browse Public Worlds\s*\((\d+)\)$/i, "Explorar Mundos Públicos ($1)"],
    [/^Created '(.+)' — copy the address and join in Minecraft to wake it!$/i, "¡Se creó '$1' — copia la dirección y entra en Minecraft para despertarlo!"],
    [/^No (private|public) worlds yet$/i, (_, t) => t === "private" ? "Aún no tienes mundos privados" : "Aún no hay mundos públicos"],
    [/^(.+)\s+is available$/i, "$1 está disponible"],
    [/^✓\s*(.+)\s+is available$/i, "✓ $1 está disponible"]
  ];

  // Containers/selectors whose contents must NEVER be auto-translated (user names, IPs, logs, legal prose)
  const SKIP_TAGS = new Set(["SCRIPT", "STYLE", "NOSCRIPT", "CODE", "PRE"]);
  const SKIP_TEXT_PARENTS = new Set(["TEXTAREA", "INPUT"]);
  const SKIP_SELECTOR = [
    "[data-no-i18n]",
    ".ip-chip",
    ".console-log",
    "#consoleLog",
    "#discordPreview",
    "#serverAddrCode",
    "#launchAddrText",
    "#launchDirectText",
    "#launchBedrockAddr",
    "#playerPickerIpCode",
    "#unpairedIpCode",
    "#joinCardTitle",
    "#pairedWorldTitle",
    "#pairedPlayerName",
    "#launchTitle",
    "#launchDescLine",
    ".world-title",
    ".world-name",
    ".world-card-title",
    ".world-desc",
    ".world-card-desc",
    ".player-pick-name",
    ".player-pick-avatar",
    ".mc-slot-title",
    ".slug-suffix"
  ].join(",");

  const origTextMap = new WeakMap();
  const origAttrMap = new WeakMap();
  let currentLang = detectInitialLang();
  let isApplying = false;
  let observer = null;
  let pendingRoots = new Set();
  let rafScheduled = false;

  function normalizeLang(v) {
    if (!v) return null;
    const s = String(v).trim().toLowerCase();
    if (s === "es" || s.startsWith("es-") || s.startsWith("es_")) return "es";
    if (s === "en" || s.startsWith("en-") || s.startsWith("en_")) return "en";
    return null;
  }

  function detectInitialLang() {
    try {
      const qs = new URLSearchParams(global.location ? global.location.search : "");
      const qLang = normalizeLang(qs.get("lang"));
      if (qLang) {
        try { localStorage.setItem(STORAGE_KEY, qLang); } catch {}
        return qLang;
      }
    } catch {}
    try {
      const saved = normalizeLang(localStorage.getItem(STORAGE_KEY));
      if (saved) return saved;
    } catch {}
    try {
      const langs = Array.isArray(navigator.languages) && navigator.languages.length
        ? navigator.languages
        : [navigator.language || ""];
      for (const l of langs) {
        const norm = normalizeLang(l);
        if (norm) return norm;
      }
    } catch {}
    return "en";
  }

  function translateToEs(raw) {
    if (typeof raw !== "string") return raw;
    const leadMatch = raw.match(/^\s*/);
    const trailMatch = raw.match(/\s*$/);
    const lead = leadMatch ? leadMatch[0] : "";
    const trail = trailMatch ? trailMatch[0] : "";
    const core = raw.replace(/\s+/g, " ").trim();
    if (!core) return raw;
    if (Object.prototype.hasOwnProperty.call(ES_EXACT, core)) {
      return lead + ES_EXACT[core] + trail;
    }
    for (let i = 0; i < ES_PATTERNS.length; i++) {
      const [re, rep] = ES_PATTERNS[i];
      if (re.test(core)) {
        return lead + core.replace(re, rep) + trail;
      }
    }
    return raw;
  }

  function translateText(raw) {
    if (currentLang !== "es") return raw;
    return translateToEs(raw);
  }

  function shouldSkipElement(el) {
    if (!el || el.nodeType !== 1) return false;
    if (SKIP_TAGS.has(el.tagName)) return true;
    try {
      if (el.matches && el.matches(SKIP_SELECTOR)) return true;
    } catch {}
    return false;
  }

  function hasSkippedAncestor(node) {
    let cur = node && node.nodeType === 1 ? node : node && node.parentElement;
    while (cur && cur.nodeType === 1) {
      if (shouldSkipElement(cur)) return true;
      cur = cur.parentElement;
    }
    return false;
  }

  function applyAttributes(el) {
    if (shouldSkipElement(el)) return;
    let map = origAttrMap.get(el);
    const attrs = ["placeholder", "title", "aria-label"];
    for (const attr of attrs) {
      if (!el.hasAttribute(attr)) continue;
      const val = el.getAttribute(attr);
      if (!map) { map = {}; origAttrMap.set(el, map); }
      if (!(attr in map)) {
        map[attr] = val;
      } else {
        const esOfOrig = translateToEs(map[attr]);
        if (val !== map[attr] && val !== esOfOrig) {
          map[attr] = val;
        }
      }
      const target = currentLang === "es" ? translateToEs(map[attr]) : map[attr];
      if (val !== target) el.setAttribute(attr, target);
    }
  }

  function applyTextNode(tn) {
    if (!tn || tn.nodeType !== 3) return;
    if (tn.parentElement && SKIP_TEXT_PARENTS.has(tn.parentElement.tagName)) return;
    const val = tn.nodeValue;
    if (!val || !val.trim()) return;
    if (hasSkippedAncestor(tn)) return;
    let orig = origTextMap.get(tn);
    if (orig === undefined) {
      orig = val;
      origTextMap.set(tn, orig);
    } else {
      const esOfOrig = translateToEs(orig);
      if (val !== orig && val !== esOfOrig) {
        orig = val;
        origTextMap.set(tn, orig);
      }
    }
    const target = currentLang === "es" ? translateToEs(orig) : orig;
    if (val !== target) tn.nodeValue = target;
  }

  function apply(root) {
    if (!document || !document.body) return;
    const targetRoot = root && root.nodeType === 1 ? root : document.body;
    isApplying = true;
    try {
      if (targetRoot === document.body) {
        document.documentElement.lang = currentLang;
        if (!document.__mauveOrigTitle) document.__mauveOrigTitle = document.title;
        document.title = currentLang === "es"
          ? translateText(document.__mauveOrigTitle)
          : document.__mauveOrigTitle;
      }
      if (hasSkippedAncestor(targetRoot)) return;
      if (targetRoot.nodeType === 1) applyAttributes(targetRoot);
      const walker = document.createTreeWalker(
        targetRoot,
        NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT,
        {
          acceptNode(node) {
            if (node.nodeType === 1 && shouldSkipElement(node)) {
              return NodeFilter.FILTER_REJECT;
            }
            return NodeFilter.FILTER_ACCEPT;
          }
        }
      );
      let cur = walker.nextNode();
      while (cur) {
        if (cur.nodeType === 1) applyAttributes(cur);
        else if (cur.nodeType === 3) applyTextNode(cur);
        cur = walker.nextNode();
      }
      syncToggleButtons();
    } finally {
      isApplying = false;
    }
  }

  function ensureToggleStyles() {
    if (document.getElementById("mauveI18nStyle")) return;
    const st = document.createElement("style");
    st.id = "mauveI18nStyle";
    st.textContent =
      ".lang-toggle-btn{display:inline-flex;align-items:center;justify-content:center;gap:4px;" +
      "height:32px;padding:0 9px;border-radius:8px;border:1px solid var(--border,rgba(255,255,255,.16));" +
      "background:transparent;color:var(--muted,#a79ea4);font-size:12px;font-weight:700;" +
      "letter-spacing:.03em;cursor:pointer;line-height:1;transition:border-color .15s,color .15s,background .15s;}" +
      ".lang-toggle-btn:hover{color:var(--text,#f5efe6);border-color:var(--accent,#d294be);background:var(--accent-soft,rgba(210,148,190,.12));}" +
      ".lang-toggle-btn svg{width:13px;height:13px;stroke:currentColor;fill:none;stroke-width:2;stroke-linecap:round;stroke-linejoin:round;}";
    document.head.appendChild(st);
  }

  function mountLangToggle() {
    if (!document || !document.body) return;
    if (document.body.getAttribute("data-no-lang-toggle") === "true") return;
    if (document.getElementById("langToggleBtn")) { syncToggleButtons(); return; }
    const themeBtn = document.getElementById("themeToggleBtn");
    if (!themeBtn || !themeBtn.parentNode) return;
    ensureToggleStyles();
    const btn = document.createElement("button");
    btn.type = "button";
    btn.id = "langToggleBtn";
    btn.className = "lang-toggle-btn";
    btn.setAttribute("data-no-i18n", "true");
    btn.addEventListener("click", () => toggleLang());
    themeBtn.parentNode.insertBefore(btn, themeBtn);
    syncToggleButtons();
  }

  function syncToggleButtons() {
    const btn = document.getElementById("langToggleBtn");
    if (!btn) return;
    const isEs = currentLang === "es";
    btn.innerHTML =
      '<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="9"/><path d="M3 12h18"/><path d="M12 3a14 14 0 0 1 0 18"/><path d="M12 3a14 14 0 0 0 0 18"/></svg>' +
      "<span>" + (isEs ? "ES" : "EN") + "</span>";
    btn.title = isEs ? "Switch language to English" : "Cambiar idioma a Español";
    btn.setAttribute("aria-label", btn.title);
  }

  function scheduleFlush() {
    if (rafScheduled) return;
    rafScheduled = true;
    requestAnimationFrame(() => {
      rafScheduled = false;
      const roots = Array.from(pendingRoots);
      pendingRoots.clear();
      if (currentLang !== "es") return;
      for (const r of roots) {
        if (r && r.isConnected) apply(r);
      }
    });
  }

  function startObserver() {
    if (observer || !document.body) return;
    observer = new MutationObserver((mutations) => {
      if (isApplying || currentLang !== "es") return;
      for (const m of mutations) {
        if (m.type === "characterData" && m.target && m.target.parentElement) {
          pendingRoots.add(m.target.parentElement);
        } else if (m.type === "childList") {
          for (const n of m.addedNodes) {
            if (n.nodeType === 1) pendingRoots.add(n);
            else if (n.nodeType === 3 && n.parentElement) pendingRoots.add(n.parentElement);
          }
        } else if (m.type === "attributes" && m.target && m.target.nodeType === 1) {
          pendingRoots.add(m.target);
        }
      }
      if (pendingRoots.size) scheduleFlush();
    });
    observer.observe(document.body, {
      childList: true,
      subtree: true,
      characterData: true,
      attributes: true,
      attributeFilter: ["placeholder", "title", "aria-label"]
    });
  }

  function setLang(lang) {
    const norm = normalizeLang(lang) || "en";
    currentLang = norm;
    try { localStorage.setItem(STORAGE_KEY, norm); } catch {}
    document.documentElement.lang = norm;
    apply(document.body);
    try {
      global.dispatchEvent(new CustomEvent("mauve:langchange", { detail: { lang: norm } }));
    } catch {}
  }

  function toggleLang() {
    setLang(currentLang === "es" ? "en" : "es");
  }

  function boot() {
    document.documentElement.lang = currentLang;
    mountLangToggle();
    apply(document.body);
    startObserver();
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", boot, { once: true });
  } else {
    boot();
  }

  global.MauveI18n = {
    getLang: () => currentLang,
    isEs: () => currentLang === "es",
    setLang,
    toggleLang,
    t: translateText,
    apply
  };
})(window);
