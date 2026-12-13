// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE
//! Texte de la confirmation native (mode administrateur). Logique pure, testée dans tests/ameliorations :
//! le texte n'est construit qu'à partir d'éléments validés par `guard` (jamais d'un texte libre venu de
//! la page), nettoyé des caractères de contrôle et de direction, tronqué, puis traduit dans les 8 langues
//! de l'application (ordre : fr, en, es, de, it, pt, zh, ja).

/// Phrases et mots fixes. Chaque variante a ses 8 traductions dans `text` : le compilateur refuse
/// qu'une variante en soit privée.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum K {
    // cadre
    Title,
    Question,
    Origin,
    More,
    // actions
    ActService,
    ActProcessKill,
    ActStartup,
    ActRegistrySet,
    ActRegistryClean,
    ActProgramStop,
    ActProgramUninstall,
    ActAppStop,
    ActAppReset,
    ActAppRemove,
    ActFeature,
    ActPower,
    ActPowerUltimate,
    ActRestorePoint,
    ActDns,
    ActDriversUpdate,
    ActDriverCatalog,
    ActExplorer,
    ActIconCache,
    ActWuReset,
    ActStoreCache,
    ActHistory,
    ActGodMode,
    ActSpotlight,
    ActClearDelivery,
    ActHibernate,
    ActToolSfc,
    ActToolDismRestore,
    ActToolDismCleanup,
    ActToolOptimize,
    ActToolFlushDns,
    ActToolWinsock,
    ActToolIpReset,
    ActToolIpRenew,
    ActOpenConsole,
    ActSysintGet,
    ActSysintRun,
    ActRecycle,
    ActDeleteDirs,
    ActCleanRun,
    ActWingetInstall,
    ActWingetUpgrade,
    ActWingetUpgradeAll,
    ActPawnIo,
    ActGpuRestart,
    ActUpdateInstall,
    ActPlanSet,
    ActReportSave,
    ActTreeExport,
    ActBackup,
    ActTaskbar,
    ActDisplaySet,
    ActHdr,
    ActUsbLabel,
    ActUndo,
    // étiquettes
    LService,
    LStartup,
    LOperation,
    LKind,
    LName,
    LLocation,
    LKeys,
    LItems,
    LCount,
    LPackage,
    LTool,
    LPreset,
    LCategories,
    LDisk,
    LDestination,
    LFeature,
    LPlan,
    LDns,
    LAdapters,
    LDisplay,
    LResolution,
    LHdr,
    LLabel,
    LMode,
    LScript,
    LId,
    LDescription,
    // mots
    WStart,
    WStop,
    WRestart,
    WEnable,
    WDisable,
    WDelete,
    WOn,
    WOff,
    WAuto,
    WDelayed,
    WManual,
    WRun,
    WFolder,
    WTask,
    WAutomatic,
    WRemoved,
    WNoteProtection,
    WNoteNotListed,
    WNoteUndo,
    WNoteDeleteRecycle,
}

const FR: usize = 0;

/// Les 8 traductions (fr, en, es, de, it, pt, zh, ja).
pub fn text(k: K) -> [&'static str; 8] {
    use K::*;
    match k {
        Title => ["Boîte à outils : confirmation requise", "Boîte à outils: confirmation required", "Boîte à outils: confirmación necesaria", "Boîte à outils: Bestätigung erforderlich", "Boîte à outils: conferma richiesta", "Boîte à outils: confirmação necessária", "Boîte à outils：需要确认", "Boîte à outils：確認が必要です"],
        Question => ["Autoriser cette action avec les droits administrateur ?", "Allow this action with administrator rights?", "¿Permitir esta acción con permisos de administrador?", "Diese Aktion mit Administratorrechten zulassen?", "Consentire questa azione con i diritti di amministratore?", "Permitir esta ação com permissões de administrador?", "是否以管理员权限允许此操作？", "管理者権限でこの操作を許可しますか？"],
        Origin => ["Cette demande vient de l'interface de la Boîte à outils. Si vous n'avez rien demandé, répondez Non.", "This request comes from the Boîte à outils interface. If you did not ask for anything, answer No.", "Esta solicitud procede de la interfaz de Boîte à outils. Si no has pedido nada, responde No.", "Diese Anfrage stammt von der Oberfläche von Boîte à outils. Wenn Sie nichts angefordert haben, antworten Sie mit Nein.", "Questa richiesta proviene dall'interfaccia di Boîte à outils. Se non hai chiesto nulla, rispondi No.", "Este pedido vem da interface do Boîte à outils. Se você não pediu nada, responda Não.", "此请求来自 Boîte à outils 界面。如果您没有进行任何操作，请选择“否”。", "この要求は Boîte à outils の画面から送られました。心当たりがない場合は「いいえ」を選んでください。"],
        More => ["… et {n} autre(s)", "… and {n} more", "… y {n} más", "… und {n} weitere", "… e altri {n}", "… e mais {n}", "… 以及另外 {n} 项", "… ほか {n} 件"],
        ActService => ["Modifier un service Windows", "Change a Windows service", "Modificar un servicio de Windows", "Einen Windows-Dienst ändern", "Modificare un servizio di Windows", "Alterar um serviço do Windows", "修改 Windows 服务", "Windows のサービスを変更"],
        ActProcessKill => ["Arrêter tous les processus de ce nom", "Stop every process with this name", "Detener todos los procesos con este nombre", "Alle Prozesse mit diesem Namen beenden", "Arrestare tutti i processi con questo nome", "Encerrar todos os processos com este nome", "结束所有同名进程", "この名前のすべてのプロセスを終了"],
        ActStartup => ["Modifier un programme au démarrage", "Change a startup program", "Modificar un programa de inicio", "Ein Autostart-Programm ändern", "Modificare un programma all'avvio", "Alterar um programa de inicialização", "修改启动项", "スタートアップ項目を変更"],
        ActRegistrySet => ["Modifier des valeurs du registre", "Change registry values", "Modificar valores del registro", "Registrywerte ändern", "Modificare valori del registro", "Alterar valores do registro", "修改注册表值", "レジストリ値を変更"],
        ActRegistryClean => ["Supprimer des entrées orphelines du registre", "Delete orphaned registry entries", "Eliminar entradas huérfanas del registro", "Verwaiste Registry-Einträge löschen", "Eliminare voci orfane del registro", "Excluir entradas órfãs do registro", "删除注册表中的孤立项", "孤立したレジストリ項目を削除"],
        ActProgramStop => ["Fermer les processus d'un programme installé", "Close the processes of an installed program", "Cerrar los procesos de un programa instalado", "Die Prozesse eines installierten Programms beenden", "Chiudere i processi di un programma installato", "Fechar os processos de um programa instalado", "关闭已安装程序的进程", "インストール済みプログラムのプロセスを終了"],
        ActProgramUninstall => ["Lancer le désinstallateur d'un programme", "Run a program's uninstaller", "Ejecutar el desinstalador de un programa", "Das Deinstallationsprogramm eines Programms starten", "Avviare il programma di disinstallazione di un programma", "Executar o desinstalador de um programa", "运行程序的卸载程序", "プログラムのアンインストーラーを実行"],
        ActAppStop => ["Fermer une application du Microsoft Store", "Close a Microsoft Store app", "Cerrar una aplicación de Microsoft Store", "Eine Microsoft-Store-App schließen", "Chiudere un'app di Microsoft Store", "Fechar um aplicativo da Microsoft Store", "关闭 Microsoft Store 应用", "Microsoft Store アプリを終了"],
        ActAppReset => ["Réinitialiser une application (ses données sont effacées)", "Reset an app (its data is erased)", "Restablecer una aplicación (se borran sus datos)", "Eine App zurücksetzen (ihre Daten werden gelöscht)", "Reimpostare un'app (i suoi dati vengono cancellati)", "Redefinir um aplicativo (seus dados são apagados)", "重置应用（其数据将被清除）", "アプリをリセット (データは消去されます)"],
        ActAppRemove => ["Désinstaller des applications Windows", "Uninstall Windows apps", "Desinstalar aplicaciones de Windows", "Windows-Apps deinstallieren", "Disinstallare app di Windows", "Desinstalar aplicativos do Windows", "卸载 Windows 应用", "Windows アプリをアンインストール"],
        ActFeature => ["Activer ou désactiver une fonctionnalité de Windows", "Turn a Windows feature on or off", "Activar o desactivar una característica de Windows", "Ein Windows-Feature ein- oder ausschalten", "Attivare o disattivare una funzionalità di Windows", "Ativar ou desativar um recurso do Windows", "启用或关闭 Windows 功能", "Windows の機能をオンまたはオフにする"],
        ActPower => ["Changer le mode d'alimentation", "Change the power plan", "Cambiar el plan de energía", "Energiesparplan ändern", "Cambiare il piano di alimentazione", "Alterar o plano de energia", "更改电源计划", "電源プランを変更"],
        ActPowerUltimate => ["Ajouter et activer le mode Performances ultimes", "Add and activate the Ultimate Performance plan", "Añadir y activar el plan Máximo rendimiento", "Energiesparplan „Ultimative Leistung“ hinzufügen und aktivieren", "Aggiungere e attivare il piano Prestazioni eccellenti", "Adicionar e ativar o plano Desempenho máximo", "添加并启用“卓越性能”电源计划", "「究極のパフォーマンス」プランを追加して有効化"],
        ActRestorePoint => ["Créer un point de restauration système", "Create a system restore point", "Crear un punto de restauración del sistema", "Einen Systemwiederherstellungspunkt erstellen", "Creare un punto di ripristino del sistema", "Criar um ponto de restauração do sistema", "创建系统还原点", "システムの復元ポイントを作成"],
        ActDns => ["Changer les serveurs DNS", "Change the DNS servers", "Cambiar los servidores DNS", "DNS-Server ändern", "Cambiare i server DNS", "Alterar os servidores DNS", "更改 DNS 服务器", "DNS サーバーを変更"],
        ActDriversUpdate => ["Installer des pilotes proposés par Windows Update", "Install drivers offered by Windows Update", "Instalar controladores ofrecidos por Windows Update", "Von Windows Update angebotene Treiber installieren", "Installare driver proposti da Windows Update", "Instalar drivers oferecidos pelo Windows Update", "安装 Windows 更新提供的驱动程序", "Windows Update が提供するドライバーをインストール"],
        ActDriverCatalog => ["Installer un pilote du Catalogue Microsoft Update", "Install a driver from the Microsoft Update Catalog", "Instalar un controlador del Catálogo de Microsoft Update", "Einen Treiber aus dem Microsoft Update-Katalog installieren", "Installare un driver dal Catalogo di Microsoft Update", "Instalar um driver do Catálogo do Microsoft Update", "安装 Microsoft Update 目录中的驱动程序", "Microsoft Update カタログのドライバーをインストール"],
        ActExplorer => ["Redémarrer l'Explorateur Windows", "Restart Windows Explorer", "Reiniciar el Explorador de Windows", "Windows-Explorer neu starten", "Riavviare Esplora risorse", "Reiniciar o Explorador do Windows", "重新启动资源管理器", "エクスプローラーを再起動"],
        ActIconCache => ["Reconstruire le cache des icônes", "Rebuild the icon cache", "Reconstruir la caché de iconos", "Symbolcache neu erstellen", "Ricostruire la cache delle icone", "Recriar o cache de ícones", "重建图标缓存", "アイコン キャッシュを再構築"],
        ActWuReset => ["Réinitialiser Windows Update (dossiers renommés en .bak)", "Reset Windows Update (folders renamed to .bak)", "Restablecer Windows Update (carpetas renombradas a .bak)", "Windows Update zurücksetzen (Ordner werden in .bak umbenannt)", "Reimpostare Windows Update (cartelle rinominate in .bak)", "Redefinir o Windows Update (pastas renomeadas para .bak)", "重置 Windows 更新（文件夹重命名为 .bak）", "Windows Update をリセット (フォルダーを .bak に名前変更)"],
        ActStoreCache => ["Vider le cache du Microsoft Store", "Clear the Microsoft Store cache", "Vaciar la caché de Microsoft Store", "Microsoft-Store-Cache leeren", "Svuotare la cache di Microsoft Store", "Limpar o cache da Microsoft Store", "清除 Microsoft Store 缓存", "Microsoft Store のキャッシュをクリア"],
        ActHistory => ["Effacer l'historique de l'Explorateur", "Clear Explorer history", "Borrar el historial del Explorador", "Explorer-Verlauf löschen", "Cancellare la cronologia di Esplora risorse", "Limpar o histórico do Explorador", "清除资源管理器历史记录", "エクスプローラーの履歴を消去"],
        ActGodMode => ["Ajouter ou retirer le dossier « Mode Dieu » du bureau", "Add or remove the “God Mode” folder on the desktop", "Añadir o quitar la carpeta «Modo Dios» del escritorio", "Den Ordner „Gottmodus“ auf dem Desktop hinzufügen oder entfernen", "Aggiungere o rimuovere la cartella «Modalità Dio» dal desktop", "Adicionar ou remover a pasta “Modo Deus” da área de trabalho", "在桌面添加或移除“上帝模式”文件夹", "デスクトップの「ゴッド モード」フォルダーを追加または削除"],
        ActSpotlight => ["Copier les images « Windows à la une » dans Images", "Copy the “Windows Spotlight” images to Pictures", "Copiar las imágenes de «Destacados de Windows» en Imágenes", "Die „Windows-Spotlight“-Bilder nach Bilder kopieren", "Copiare le immagini «In evidenza di Windows» in Immagini", "Copiar as imagens do “Windows Spotlight” para Imagens", "将“Windows 聚焦”图片复制到“图片”", "「Windows スポットライト」の画像を「ピクチャ」にコピー"],
        ActClearDelivery => ["Vider le cache d'optimisation de la distribution", "Clear the Delivery Optimization cache", "Vaciar la caché de Optimización de distribución", "Cache der Übermittlungsoptimierung leeren", "Svuotare la cache di Ottimizzazione recapito", "Limpar o cache da Otimização de Entrega", "清除传递优化缓存", "配信の最適化キャッシュをクリア"],
        ActHibernate => ["Activer ou désactiver la veille prolongée", "Turn hibernation on or off", "Activar o desactivar la hibernación", "Ruhezustand ein- oder ausschalten", "Attivare o disattivare l'ibernazione", "Ativar ou desativar a hibernação", "启用或关闭休眠", "休止状態をオンまたはオフにする"],
        ActToolSfc => ["Lancer le vérificateur de fichiers système (SFC /scannow)", "Run System File Checker (SFC /scannow)", "Ejecutar el Comprobador de archivos de sistema (SFC /scannow)", "Systemdateiprüfung ausführen (SFC /scannow)", "Eseguire il Controllo file di sistema (SFC /scannow)", "Executar o Verificador de Arquivos do Sistema (SFC /scannow)", "运行系统文件检查器 (SFC /scannow)", "システム ファイル チェッカー (SFC /scannow) を実行"],
        ActToolDismRestore => ["Réparer l'image de Windows (DISM /RestoreHealth)", "Repair the Windows image (DISM /RestoreHealth)", "Reparar la imagen de Windows (DISM /RestoreHealth)", "Windows-Abbild reparieren (DISM /RestoreHealth)", "Riparare l'immagine di Windows (DISM /RestoreHealth)", "Reparar a imagem do Windows (DISM /RestoreHealth)", "修复 Windows 映像 (DISM /RestoreHealth)", "Windows イメージを修復 (DISM /RestoreHealth)"],
        ActToolDismCleanup => ["Nettoyer le magasin de composants (DISM /StartComponentCleanup)", "Clean the component store (DISM /StartComponentCleanup)", "Limpiar el almacén de componentes (DISM /StartComponentCleanup)", "Komponentenspeicher bereinigen (DISM /StartComponentCleanup)", "Pulire l'archivio dei componenti (DISM /StartComponentCleanup)", "Limpar o repositório de componentes (DISM /StartComponentCleanup)", "清理组件存储 (DISM /StartComponentCleanup)", "コンポーネント ストアをクリーンアップ (DISM /StartComponentCleanup)"],
        ActToolOptimize => ["Optimiser un disque (défragmentation ou TRIM)", "Optimize a drive (defragmentation or TRIM)", "Optimizar una unidad (desfragmentación o TRIM)", "Ein Laufwerk optimieren (Defragmentierung oder TRIM)", "Ottimizzare un'unità (deframmentazione o TRIM)", "Otimizar uma unidade (desfragmentação ou TRIM)", "优化驱动器（碎片整理或 TRIM）", "ドライブを最適化 (デフラグまたは TRIM)"],
        ActToolFlushDns => ["Vider le cache DNS", "Flush the DNS cache", "Vaciar la caché DNS", "DNS-Cache leeren", "Svuotare la cache DNS", "Limpar o cache DNS", "清除 DNS 缓存", "DNS キャッシュをクリア"],
        ActToolWinsock => ["Réinitialiser Winsock (redémarrage nécessaire)", "Reset Winsock (restart required)", "Restablecer Winsock (hay que reiniciar)", "Winsock zurücksetzen (Neustart erforderlich)", "Reimpostare Winsock (riavvio necessario)", "Redefinir o Winsock (reinicialização necessária)", "重置 Winsock（需要重启）", "Winsock をリセット (再起動が必要)"],
        ActToolIpReset => ["Réinitialiser TCP/IP (redémarrage nécessaire)", "Reset TCP/IP (restart required)", "Restablecer TCP/IP (hay que reiniciar)", "TCP/IP zurücksetzen (Neustart erforderlich)", "Reimpostare TCP/IP (riavvio necessario)", "Redefinir o TCP/IP (reinicialização necessária)", "重置 TCP/IP（需要重启）", "TCP/IP をリセット (再起動が必要)"],
        ActToolIpRenew => ["Renouveler l'adresse IP", "Renew the IP address", "Renovar la dirección IP", "IP-Adresse erneuern", "Rinnovare l'indirizzo IP", "Renovar o endereço IP", "更新 IP 地址", "IP アドレスを更新"],
        ActOpenConsole => ["Ouvrir un outil de Windows avec les droits administrateur", "Open a Windows tool with administrator rights", "Abrir una herramienta de Windows con permisos de administrador", "Ein Windows-Programm mit Administratorrechten öffnen", "Aprire uno strumento di Windows con i diritti di amministratore", "Abrir uma ferramenta do Windows com permissões de administrador", "以管理员权限打开 Windows 工具", "管理者権限で Windows のツールを開く"],
        ActSysintGet => ["Télécharger des outils Sysinternals depuis live.sysinternals.com", "Download Sysinternals tools from live.sysinternals.com", "Descargar herramientas Sysinternals de live.sysinternals.com", "Sysinternals-Tools von live.sysinternals.com herunterladen", "Scaricare strumenti Sysinternals da live.sysinternals.com", "Baixar ferramentas Sysinternals de live.sysinternals.com", "从 live.sysinternals.com 下载 Sysinternals 工具", "live.sysinternals.com から Sysinternals ツールをダウンロード"],
        ActSysintRun => ["Lancer un outil Sysinternals avec les droits administrateur", "Run a Sysinternals tool with administrator rights", "Ejecutar una herramienta Sysinternals con permisos de administrador", "Ein Sysinternals-Tool mit Administratorrechten starten", "Avviare uno strumento Sysinternals con i diritti di amministratore", "Executar uma ferramenta Sysinternals com permissões de administrador", "以管理员权限运行 Sysinternals 工具", "管理者権限で Sysinternals ツールを実行"],
        ActRecycle => ["Mettre des fichiers ou dossiers à la Corbeille", "Move files or folders to the Recycle Bin", "Mover archivos o carpetas a la Papelera", "Dateien oder Ordner in den Papierkorb verschieben", "Spostare file o cartelle nel Cestino", "Mover arquivos ou pastas para a Lixeira", "将文件或文件夹移到回收站", "ファイルまたはフォルダーをごみ箱に移動"],
        ActDeleteDirs => ["Supprimer des dossiers vides", "Delete empty folders", "Eliminar carpetas vacías", "Leere Ordner löschen", "Eliminare cartelle vuote", "Excluir pastas vazias", "删除空文件夹", "空のフォルダーを削除"],
        ActCleanRun => ["Nettoyer les catégories de fichiers suivantes", "Clean the following file categories", "Limpiar las siguientes categorías de archivos", "Die folgenden Dateikategorien bereinigen", "Pulire le seguenti categorie di file", "Limpar as seguintes categorias de arquivos", "清理以下文件类别", "次のファイル カテゴリをクリーンアップ"],
        ActWingetInstall => ["Installer un logiciel avec winget", "Install software with winget", "Instalar un programa con winget", "Software mit winget installieren", "Installare un programma con winget", "Instalar um programa com o winget", "使用 winget 安装软件", "winget でソフトウェアをインストール"],
        ActWingetUpgrade => ["Mettre à jour un logiciel avec winget", "Update software with winget", "Actualizar un programa con winget", "Software mit winget aktualisieren", "Aggiornare un programma con winget", "Atualizar um programa com o winget", "使用 winget 更新软件", "winget でソフトウェアを更新"],
        ActWingetUpgradeAll => ["Mettre à jour tous les logiciels connus de winget", "Update all software known to winget", "Actualizar todos los programas conocidos por winget", "Alle von winget erkannten Programme aktualisieren", "Aggiornare tutti i programmi noti a winget", "Atualizar todos os programas conhecidos pelo winget", "更新 winget 已知的所有软件", "winget が認識するすべてのソフトウェアを更新"],
        ActPawnIo => ["Installer PawnIO (pilote de lecture des capteurs)", "Install PawnIO (sensor reading driver)", "Instalar PawnIO (controlador de lectura de sensores)", "PawnIO installieren (Treiber zum Auslesen der Sensoren)", "Installare PawnIO (driver di lettura dei sensori)", "Instalar o PawnIO (driver de leitura de sensores)", "安装 PawnIO（传感器读取驱动）", "PawnIO (センサー読み取りドライバー) をインストール"],
        ActGpuRestart => ["Redémarrer le pilote graphique (l'écran devient noir un instant)", "Restart the graphics driver (the screen goes black for a moment)", "Reiniciar el controlador gráfico (la pantalla se queda en negro un momento)", "Grafiktreiber neu starten (der Bildschirm wird kurz schwarz)", "Riavviare il driver grafico (lo schermo diventa nero per un attimo)", "Reiniciar o driver gráfico (a tela fica preta por um instante)", "重启显卡驱动（屏幕会短暂变黑）", "グラフィックス ドライバーを再起動 (画面が一瞬暗くなります)"],
        ActUpdateInstall => ["Installer la mise à jour de la Boîte à outils et redémarrer", "Install the Boîte à outils update and restart", "Instalar la actualización de Boîte à outils y reiniciar", "Das Update von Boîte à outils installieren und neu starten", "Installare l'aggiornamento di Boîte à outils e riavviare", "Instalar a atualização do Boîte à outils e reiniciar", "安装 Boîte à outils 更新并重新启动", "Boîte à outils の更新をインストールして再起動"],
        ActPlanSet => ["Modifier le nettoyage automatique (tâche planifiée)", "Change the automatic cleanup (scheduled task)", "Modificar la limpieza automática (tarea programada)", "Die automatische Bereinigung ändern (geplante Aufgabe)", "Modificare la pulizia automatica (operazione pianificata)", "Alterar a limpeza automática (tarefa agendada)", "修改自动清理（计划任务）", "自動クリーンアップを変更 (タスク スケジューラ)"],
        ActReportSave => ["Enregistrer le rapport de santé dans Documents et l'ouvrir", "Save the health report in Documents and open it", "Guardar el informe de estado en Documentos y abrirlo", "Den Zustandsbericht in Dokumente speichern und öffnen", "Salvare il rapporto di integrità in Documenti e aprirlo", "Salvar o relatório de integridade em Documentos e abri-lo", "将健康报告保存到“文档”并打开", "正常性レポートを「ドキュメント」に保存して開く"],
        ActTreeExport => ["Exporter l'analyse du disque en CSV dans Téléchargements", "Export the disk analysis as CSV to Downloads", "Exportar el análisis del disco como CSV a Descargas", "Die Datenträgeranalyse als CSV in Downloads exportieren", "Esportare l'analisi del disco in CSV in Download", "Exportar a análise do disco em CSV para Downloads", "将磁盘分析导出为 CSV 到“下载”", "ディスク分析を CSV として「ダウンロード」に書き出す"],
        ActBackup => ["Copier des fichiers dans une sauvegarde", "Copy files into a backup", "Copiar archivos en una copia de seguridad", "Dateien in eine Sicherung kopieren", "Copiare file in un backup", "Copiar arquivos para um backup", "将文件复制到备份中", "ファイルをバックアップにコピー"],
        ActTaskbar => ["Modifier la barre des tâches transparente", "Change the transparent taskbar", "Modificar la barra de tareas transparente", "Die transparente Taskleiste ändern", "Modificare la barra delle applicazioni trasparente", "Alterar a barra de tarefas transparente", "修改透明任务栏", "透明なタスク バーの設定を変更"],
        ActDisplaySet => ["Changer le mode d'un écran", "Change a display mode", "Cambiar el modo de una pantalla", "Den Modus eines Bildschirms ändern", "Cambiare la modalità di uno schermo", "Alterar o modo de uma tela", "更改显示器模式", "ディスプレイのモードを変更"],
        ActHdr => ["Activer ou désactiver le HDR d'un écran", "Turn HDR on or off for a display", "Activar o desactivar HDR en una pantalla", "HDR für einen Bildschirm ein- oder ausschalten", "Attivare o disattivare l'HDR di uno schermo", "Ativar ou desativar o HDR de uma tela", "启用或关闭显示器的 HDR", "ディスプレイの HDR をオンまたはオフにする"],
        ActUsbLabel => ["Renommer un port USB", "Rename a USB port", "Cambiar el nombre de un puerto USB", "Einen USB-Anschluss umbenennen", "Rinominare una porta USB", "Renomear uma porta USB", "重命名 USB 端口", "USB ポートの名前を変更"],
        ActUndo => ["Annuler une modification de l'Historique", "Undo a change from the History", "Deshacer un cambio del Historial", "Eine Änderung aus dem Verlauf rückgängig machen", "Annullare una modifica della Cronologia", "Desfazer uma alteração do Histórico", "撤销历史记录中的一项更改", "履歴の変更を元に戻す"],
        LService => ["Service", "Service", "Servicio", "Dienst", "Servizio", "Serviço", "服务", "サービス"],
        LStartup => ["Démarrage", "Startup type", "Inicio", "Starttyp", "Avvio", "Inicialização", "启动类型", "スタートアップの種類"],
        LOperation => ["Opération", "Operation", "Operación", "Vorgang", "Operazione", "Operação", "操作", "操作"],
        LKind => ["Type", "Type", "Tipo", "Typ", "Tipo", "Tipo", "类型", "種類"],
        LName => ["Nom", "Name", "Nombre", "Name", "Nome", "Nome", "名称", "名前"],
        LLocation => ["Emplacement", "Location", "Ubicación", "Speicherort", "Posizione", "Local", "位置", "場所"],
        LKeys => ["Valeurs du registre", "Registry values", "Valores del registro", "Registrywerte", "Valori del registro", "Valores do registro", "注册表值", "レジストリ値"],
        LItems => ["Éléments", "Items", "Elementos", "Elemente", "Elementi", "Itens", "项目", "項目"],
        LCount => ["Nombre", "Count", "Cantidad", "Anzahl", "Numero", "Quantidade", "数量", "件数"],
        LPackage => ["Paquet", "Package", "Paquete", "Paket", "Pacchetto", "Pacote", "软件包", "パッケージ"],
        LTool => ["Outil", "Tool", "Herramienta", "Werkzeug", "Strumento", "Ferramenta", "工具", "ツール"],
        LPreset => ["Préréglage", "Preset", "Ajuste predefinido", "Voreinstellung", "Preimpostazione", "Predefinição", "预设", "プリセット"],
        LCategories => ["Catégories", "Categories", "Categorías", "Kategorien", "Categorie", "Categorias", "类别", "カテゴリ"],
        LDisk => ["Disque", "Drive", "Unidad", "Laufwerk", "Unità", "Unidade", "驱动器", "ドライブ"],
        LDestination => ["Destination", "Destination", "Destino", "Ziel", "Destinazione", "Destino", "目标位置", "コピー先"],
        LFeature => ["Fonctionnalité", "Feature", "Característica", "Feature", "Funzionalità", "Recurso", "功能", "機能"],
        LPlan => ["Mode d'alimentation (identifiant)", "Power plan (identifier)", "Plan de energía (identificador)", "Energiesparplan (Kennung)", "Piano di alimentazione (identificatore)", "Plano de energia (identificador)", "电源计划（标识符）", "電源プラン (識別子)"],
        LDns => ["Serveurs DNS", "DNS servers", "Servidores DNS", "DNS-Server", "Server DNS", "Servidores DNS", "DNS 服务器", "DNS サーバー"],
        LAdapters => ["Cartes réseau (indices)", "Network adapters (indexes)", "Adaptadores de red (índices)", "Netzwerkadapter (Indizes)", "Schede di rete (indici)", "Adaptadores de rede (índices)", "网络适配器（索引）", "ネットワーク アダプター (インデックス)"],
        LDisplay => ["Écran", "Display", "Pantalla", "Bildschirm", "Schermo", "Tela", "显示器", "ディスプレイ"],
        LResolution => ["Résolution", "Resolution", "Resolución", "Auflösung", "Risoluzione", "Resolução", "分辨率", "解像度"],
        LHdr => ["HDR", "HDR", "HDR", "HDR", "HDR", "HDR", "HDR", "HDR"],
        LLabel => ["Nom proposé", "New name", "Nombre nuevo", "Neuer Name", "Nuovo nome", "Novo nome", "新名称", "新しい名前"],
        LMode => ["Réglage", "Setting", "Ajuste", "Einstellung", "Impostazione", "Configuração", "设置", "設定"],
        LScript => ["Opération enregistrée", "Recorded operation", "Operación registrada", "Aufgezeichneter Vorgang", "Operazione registrata", "Operação registrada", "已记录的操作", "記録された操作"],
        LId => ["Numéro", "Number", "Número", "Nummer", "Numero", "Número", "编号", "番号"],
        LDescription => ["Description", "Description", "Descripción", "Beschreibung", "Descrizione", "Descrição", "说明", "説明"],
        WStart => ["démarrer le service", "start the service", "iniciar el servicio", "Dienst starten", "avviare il servizio", "iniciar o serviço", "启动服务", "サービスを開始"],
        WStop => ["arrêter le service", "stop the service", "detener el servicio", "Dienst beenden", "arrestare il servizio", "parar o serviço", "停止服务", "サービスを停止"],
        WRestart => ["redémarrer le service", "restart the service", "reiniciar el servicio", "Dienst neu starten", "riavviare il servizio", "reiniciar o serviço", "重新启动服务", "サービスを再起動"],
        WEnable => ["activer", "enable", "activar", "aktivieren", "attivare", "ativar", "启用", "有効にする"],
        WDisable => ["désactiver", "disable", "desactivar", "deaktivieren", "disattivare", "desativar", "禁用", "無効にする"],
        WDelete => ["supprimer", "delete", "eliminar", "löschen", "eliminare", "excluir", "删除", "削除"],
        WOn => ["activé", "on", "activado", "ein", "attivato", "ativado", "开", "オン"],
        WOff => ["désactivé", "off", "desactivado", "aus", "disattivato", "desativado", "关", "オフ"],
        WAuto => ["automatique", "automatic", "automático", "automatisch", "automatico", "automático", "自动", "自動"],
        WDelayed => ["automatique (différé)", "automatic (delayed start)", "automático (retrasado)", "automatisch (verzögerter Start)", "automatico (avvio ritardato)", "automático (atrasado)", "自动（延迟启动）", "自動 (遅延開始)"],
        WManual => ["manuel", "manual", "manual", "manuell", "manuale", "manual", "手动", "手動"],
        WRun => ["programme lancé par le registre (clé Run)", "program started from the registry (Run key)", "programa iniciado desde el registro (clave Run)", "über die Registry gestartetes Programm (Run-Schlüssel)", "programma avviato dal registro (chiave Run)", "programa iniciado pelo registro (chave Run)", "由注册表启动的程序（Run 项）", "レジストリから起動するプログラム (Run キー)"],
        WFolder => ["fichier du dossier Démarrage", "file in the Startup folder", "archivo de la carpeta Inicio", "Datei im Autostart-Ordner", "file nella cartella Esecuzione automatica", "arquivo da pasta Inicializar", "“启动”文件夹中的文件", "スタートアップ フォルダーのファイル"],
        WTask => ["tâche planifiée", "scheduled task", "tarea programada", "geplante Aufgabe", "operazione pianificata", "tarefa agendada", "计划任务", "タスク スケジューラのタスク"],
        WAutomatic => ["automatiques (attribués par la box)", "automatic (assigned by the router)", "automáticos (asignados por el router)", "automatisch (vom Router zugewiesen)", "automatici (assegnati dal router)", "automáticos (atribuídos pelo roteador)", "自动（由路由器分配）", "自動 (ルーターが割り当て)"],
        WRemoved => ["(supprimée)", "(removed)", "(eliminado)", "(entfernt)", "(rimosso)", "(removido)", "（删除）", "(削除)"],
        WNoteProtection => ["La protection du système sera activée sur le lecteur système si elle ne l'est pas.", "System protection will be turned on for the system drive if it is not already.", "La protección del sistema se activará en la unidad del sistema si no lo está.", "Der Computerschutz wird für das Systemlaufwerk aktiviert, falls nötig.", "La protezione del sistema verrà attivata sull'unità di sistema se non lo è già.", "A proteção do sistema será ativada na unidade do sistema, se ainda não estiver.", "如果尚未启用，将为系统驱动器启用系统保护。", "有効でない場合、システム ドライブのシステム保護がオンになります。"],
        WNoteNotListed => ["Les éléments ci-dessus sont les premiers de la liste ; les autres sont concernés aussi.", "The items above are the first of the list; the others are affected too.", "Los elementos anteriores son los primeros de la lista; los demás también se ven afectados.", "Die obigen Elemente sind die ersten der Liste; die übrigen sind ebenfalls betroffen.", "Gli elementi sopra sono i primi dell'elenco; anche gli altri sono interessati.", "Os itens acima são os primeiros da lista; os demais também são afetados.", "上面列出的是前几项，其余项目同样受影响。", "上は一覧の先頭です。残りの項目も対象になります。"],
        WNoteUndo => ["La modification pourra être annulée depuis l'Historique si elle y est inscrite.", "The change can be undone from the History if it is recorded there.", "El cambio se podrá deshacer desde el Historial si queda registrado.", "Die Änderung kann im Verlauf rückgängig gemacht werden, sofern sie dort eingetragen wird.", "La modifica potrà essere annullata dalla Cronologia, se vi viene registrata.", "A alteração poderá ser desfeita pelo Histórico, se for registrada lá.", "如果该更改记录在历史记录中，可以从那里撤销。", "履歴に記録される場合は、そこから元に戻せます。"],
        WNoteDeleteRecycle => ["Les éléments vont à la Corbeille et restent récupérables tant qu'elle n'est pas vidée.", "Items go to the Recycle Bin and can be restored until it is emptied.", "Los elementos van a la Papelera y se pueden recuperar mientras no se vacíe.", "Die Elemente gehen in den Papierkorb und lassen sich wiederherstellen, bis er geleert wird.", "Gli elementi vanno nel Cestino e restano recuperabili finché non viene svuotato.", "Os itens vão para a Lixeira e podem ser restaurados até que ela seja esvaziada.", "项目将移到回收站，在清空之前可以恢复。", "項目はごみ箱に移動し、ごみ箱を空にするまで復元できます。"],
    }
}

pub fn tr(k: K, lang: usize) -> &'static str {
    text(k)[lang.min(7)]
}

/// Valeur d'une ligne : texte validé venant de l'hôte ou de la demande, ou mot fixe traduit.
#[derive(Clone, Debug)]
pub enum Val {
    Text(String),
    Word(K),
}

/// Élément d'une liste.
#[derive(Clone, Debug)]
pub enum Item {
    Plain(String),
    /// cible = valeur
    Assign(String, String),
    /// cible = (supprimée)
    Remove(String),
}

#[derive(Clone, Debug)]
pub enum Line {
    Field(K, Val),
    /// étiquette, éléments affichés (les 5 premiers au plus), nombre total
    List(K, Vec<Item>, usize),
    Note(K),
}

/// Ce qui est montré à l'utilisateur : une action et ses cibles exactes.
#[derive(Clone, Debug)]
pub struct Prompt {
    pub action: K,
    pub lines: Vec<Line>,
}

/// Nombre d'éléments détaillés dans une liste.
pub const LIST_SHOWN: usize = 5;
const FIELD_MAX: usize = 160;
const ITEM_MAX: usize = 180;

impl Prompt {
    pub fn new(action: K) -> Prompt {
        Prompt { action, lines: Vec::new() }
    }
    pub fn text(mut self, label: K, value: impl Into<String>) -> Prompt {
        self.lines.push(Line::Field(label, Val::Text(value.into())));
        self
    }
    pub fn word(mut self, label: K, word: K) -> Prompt {
        self.lines.push(Line::Field(label, Val::Word(word)));
        self
    }
    /// Liste de tous les éléments ; seuls les `LIST_SHOWN` premiers sont gardés pour l'affichage.
    pub fn list(mut self, label: K, all: Vec<Item>) -> Prompt {
        let total = all.len();
        self.lines.push(Line::List(label, all.into_iter().take(LIST_SHOWN).collect(), total));
        self
    }
    pub fn note(mut self, note: K) -> Prompt {
        self.lines.push(Line::Note(note));
        self
    }
}

/// Texte affichable : caractères de contrôle, de direction et invisibles remplacés ou retirés, longueur bornée.
pub fn clean(s: &str, max: usize) -> String {
    let mut out = String::new();
    let mut n = 0;
    for c in s.chars() {
        let c = match c {
            c if c.is_control() => ' ',
            '\u{2028}' | '\u{2029}' => ' ',
            // direction du texte, espaces de largeur nulle, jonctions, caractères de formatage
            '\u{061C}' | '\u{180E}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}' | '\u{FFF9}'..='\u{FFFB}' | '\u{E0000}'..='\u{E007F}' => continue,
            c => c,
        };
        if n == max {
            out.push('…');
            return out;
        }
        out.push(c);
        n += 1;
    }
    out
}

fn item_text(i: &Item, lang: usize) -> String {
    match i {
        Item::Plain(s) => clean(s, ITEM_MAX),
        Item::Assign(a, b) => format!("{} = {}", clean(a, ITEM_MAX), clean(b, 60)),
        Item::Remove(a) => format!("{} = {}", clean(a, ITEM_MAX), tr(K::WRemoved, lang)),
    }
}

/// (titre, corps) de la boîte de dialogue, dans la langue `lang` (0 = français … 7 = japonais).
pub fn render(p: &Prompt, lang: usize) -> (String, String) {
    let mut body = String::new();
    body.push_str(tr(p.action, lang));
    body.push_str("\n\n");
    for l in &p.lines {
        match l {
            Line::Field(k, v) => {
                let v = match v {
                    Val::Text(s) => clean(s, FIELD_MAX),
                    Val::Word(w) => tr(*w, lang).to_string(),
                };
                body.push_str(&format!("{} : {}\n", tr(*k, lang), v));
            }
            Line::List(k, items, total) => {
                body.push_str(&format!("{} ({}) :\n", tr(*k, lang), total));
                for i in items {
                    body.push_str("  • ");
                    body.push_str(&item_text(i, lang));
                    body.push('\n');
                }
                if *total > items.len() {
                    body.push_str("  ");
                    body.push_str(&tr(K::More, lang).replace("{n}", &(total - items.len()).to_string()));
                    body.push('\n');
                }
            }
            Line::Note(k) => {
                body.push_str(tr(*k, lang));
                body.push('\n');
            }
        }
    }
    body.push('\n');
    body.push_str(tr(K::Origin, lang));
    body.push_str("\n\n");
    body.push_str(tr(K::Question, lang));
    (tr(K::Title, lang).to_string(), body)
}

/// Français : langue d'origine des clés.
pub const LANG_FR: usize = FR;
