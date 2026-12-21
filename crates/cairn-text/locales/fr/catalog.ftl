# The help of every action: short, does, example, and each argument.

-bin = cairn

task-new-short = Créer une tâche
task-new-does = Créer une tâche, avec ceux de ses attributs qui sont donnés.
task-new-example =
    { -bin } task new "Write the spec" --column todo --priority high --label spec --deadline 2026-09-01
    { -bin } task new "Ship it" --objective 2
    { -bin } task new "Write the spec" --desc - < notes.md
task-new--title = le nom de la tâche ; #label, !priorité et ^échéance y sont lus, \# garde le signe comme texte
task-new--desc = ce qu'est la tâche ; ce qui a été fait ou décidé va dans ses notes
task-new--column = la colonne où elle est
task-new--priority = la priorité qu'elle porte
task-new--label = un label qu'elle porte ; pour changer, x ou +x en ajoute un, -x en retire un, =x les remplace tous
task-new--ref = une référence à une chose hors de cairn, préfixe:suffixe (ado:74337) ; une seule tâche la porte ; pour changer, x ou +x en ajoute une, -x en retire une, =x les remplace toutes
task-new--blocker = le numéro d'une tâche qui la bloque ; pour changer, 3 ou +3 en ajoute un, -3 en retire un, =3 les remplace tous
task-new--link = le numéro d'une tâche liée ; pour changer, 3 ou +3 en ajoute un, -3 en retire un, =3 les remplace tous
task-new--reason = ce qui la bloque et n'est pas une tâche de cairn
task-new--deadline = le jour où elle est attendue, et une heure si voulue : 2026-09-01 14:00
task-new--remind = un rappel avant l'échéance : 1d, 1h, 0 pour à l'heure
task-new--until = cachée du tableau jusqu'à un jour : +3d, 2027-06-21, ou un temps avant l'échéance : 15d ; vide pour la montrer de nouveau
task-new--estimate = le temps qu'elle devrait prendre
task-new--spent = le temps passé dessus, temps de focus compris ; +30m ajoute du temps aujourd'hui, -15m en retire
task-new--objective = le numéro d'un objectif qu'elle sert ; pour changer, 4 ou +4 en ajoute un, -1 en retire un, =4 les remplace tous
task-new--steps = ses étapes, une par ligne : "[x] son titre" pour une faite, "[ ] son titre" pour une non faite ; elles remplacent ses étapes
task-new--every = une règle de retour, en mots simples : every weekday 10:30, every other thursday 14:00, every 3 days after done, every monday 10 times, every day until 2026-12-31 ; la tâche est sa première occurrence
task-new--after-done = compter la règle depuis le jour où la dernière est faite, plutôt que sur le calendrier
task-new--from = le jour d'où la règle compte ; aujourd'hui s'il n'est pas dit

task-list-short = Lister les tâches, toutes ou certaines
task-list-does = Lister toutes les tâches, ou seulement celles qui portent tout ce qui est nommé. Une tâche doit tout porter, pas une seule chose. Avec des numéros, seulement ces tâches, archivées ou non, la réponse disant sous unknown quel numéro n'est pas une tâche. Chaque ligne porte tous les champs, ou seulement ceux nommés. Avec une limite ou un décalage, seulement cette page, dans l'ordre du tableau, la réponse disant sous total combien il y en a en tout. Avec count, aucune ligne : seulement combien sont dans chaque colonne ou portent chaque label.
task-list-example =
    { -bin } task list
    { -bin } task list --filter "column:todo priority:high"
    { -bin } task list --filter "label:team archived"
    { -bin } task list --filter '#25 #18'
    { -bin } task list --limit 50 --offset 100
    { -bin } task list --count state
task-list--column = garder seulement les tâches de cette colonne
task-list--priority = garder seulement les tâches de cette priorité
task-list--label = garder seulement les tâches qui portent ce label ; a|b pour l'un ou l'autre, -a pour celles qui ne l'ont pas ; nommé deux fois, seulement celles qui remplissent les deux
task-list--ref = garder seulement la tâche qui porte cette référence ; ado: garde toutes les références de ce préfixe
task-list--objective = garder seulement les tâches qui servent cet objectif ou l'un de ses sous-objectifs
task-list--deadline-before = garder seulement les tâches dont l'échéance tombe ce jour ou avant
task-list--unblocked = garder seulement les tâches que rien n'arrête : aucune tâche ouverte qui les bloque, et aucune raison donnée
task-list--focus = garder seulement les tâches en focus
task-list--no-focus = garder seulement les tâches hors focus
task-list--archived = garder seulement les tâches archivées, au lieu de celles encore sur le tableau
task-list--with-archived = garder les tâches du tableau et celles qui en sont retirées
task-list--waiting = garder seulement les tâches cachées jusqu'à un jour à venir
task-list--itself = garder les tâches qui servent l'objectif nommé lui-même, sans celles qui servent seulement ses sous-objectifs
task-list--blocker = garder seulement les tâches que cette tâche bloque
task-list--view = le nom d'une vue, dont les filtres gardent d'abord les tâches ; un filtre à côté réduit encore, et les tâches hors d'elle qui touchent une tâche gardée sont nommées sous outside
task-list--number = le numéro d'une tâche à donner, et aucune autre ; nommé deux fois, les deux — archivées ou non, et un numéro sans tâche est dit sous unknown
task-list--fields = les champs que porte la ligne de chaque tâche dans la réponse JSON, parmi number, title, column, archived, priority, labels, blocked_by, linked, reason, deadline, estimate, time_spent, objectives, described, series, blocks, overdue, due_in, age, objective_late, dropped ; tous s'il n'est pas nommé
task-list--count = ne donner aucune ligne, seulement combien des tâches gardées sont dans chaque colonne (state) ou portent chaque label (label), et sous total combien il y en a en tout
task-list--series = garder seulement les occurrences de cette série, par son numéro ; nommé seul, ou 0, les occurrences de toutes les séries
task-list--limit = donner au plus ce nombre de tâches, dans l'ordre du tableau, la réponse disant alors sous total combien il y en a en tout
task-list--offset = laisser d'abord de côté ce nombre de tâches, dans l'ordre du tableau, la réponse disant alors sous total combien il y en a en tout ; après la dernière, aucune tâche
task-list--filter = garder seulement ce que nomme l'expression : clé:valeur, -clé:valeur pour non, a|b pour ou, une clé seule pour un drapeau, un mot à chercher ; la référence liste les clés de cette commande
task-list--search = garder seulement les tâches qui portent chacun de ses mots, où que ce soit dans leurs faits

task-show-short = Montrer ce que porte une tâche
task-show-does = Montrer ce que porte une tâche, ses étapes, son avancement, et où vit ce qui a été écrit sur elle ailleurs. Ce dossier reçoit une note datée du travail — un fichier par entrée, ajouté à côté des autres — plutôt que la description, qu'une modification réécrit en entier.
task-show-example = { -bin } task show 1
task-show--number = le numéro de la tâche

task-edit-short = Changer ce que porte une tâche
task-edit-does = Changer ce que porte une tâche. Passée à done alors qu'une de ses étapes est encore ouverte, elle est refusée sans confirmation ; confirmée, ses étapes sont cochées avec elle.
task-edit-example =
    { -bin } task edit 1 --column current --estimate 2h
    { -bin } task edit 1 --label +urgent --label -spec
    { -bin } task edit 5 --column blocked --blocker 3 --reason "the client's answer"
task-edit--number = le numéro de la tâche
task-edit--title = le nom de la tâche
task-edit--desc = ce qu'est la tâche ; ce qui a été fait ou décidé va dans ses notes
task-edit--column = la colonne où elle est
task-edit--priority = la priorité qu'elle porte
task-edit--label = un label qu'elle porte ; pour changer, x ou +x en ajoute un, -x en retire un, =x les remplace tous
task-edit--ref = une référence à une chose hors de cairn, préfixe:suffixe (ado:74337) ; une seule tâche la porte ; pour changer, x ou +x en ajoute une, -x en retire une, =x les remplace toutes
task-edit--blocker = le numéro d'une tâche qui la bloque ; pour changer, 3 ou +3 en ajoute un, -3 en retire un, =3 les remplace tous
task-edit--link = le numéro d'une tâche liée ; pour changer, 3 ou +3 en ajoute un, -3 en retire un, =3 les remplace tous
task-edit--reason = ce qui la bloque et n'est pas une tâche de cairn
task-edit--deadline = le jour où elle est attendue, et une heure si voulue : 2026-09-01 14:00
task-edit--remind = un rappel avant l'échéance : 1d, 1h, 0 pour à l'heure
task-edit--until = cachée du tableau jusqu'à un jour : +3d, 2027-06-21, ou un temps avant l'échéance : 15d ; vide pour la montrer de nouveau
task-edit--estimate = le temps qu'elle devrait prendre
task-edit--spent = le temps passé dessus, temps de focus compris ; +30m ajoute du temps aujourd'hui, -15m en retire
task-edit--objective = le numéro d'un objectif qu'elle sert ; pour changer, 4 ou +4 en ajoute un, -1 en retire un, =4 les remplace tous
task-edit--steps = ses étapes, une par ligne : "[x] son titre" pour une faite, "[ ] son titre" pour une non faite ; elles remplacent ses étapes
task-edit--replace = un morceau de la description à changer, présent exactement une fois ; --by dit ce qui le remplace
task-edit--by = ce qui remplace le morceau que nomme --replace ; vide le retire
task-edit--every = une règle de retour, en mots simples : every weekday 10:30, every other thursday 14:00, every 3 days after done, every monday 10 times, every day until 2026-12-31 ; la tâche est sa première occurrence
task-edit--after-done = compter la règle depuis le jour où la dernière est faite, plutôt que sur le calendrier
task-edit--from = le jour d'où la règle compte ; aujourd'hui s'il n'est pas dit
task-edit--series = changer aussi la série dont elle est une occurrence, pour les suivantes : ce qui est nommé parmi son titre, sa priorité, ses labels, son estimation, ses étapes et ses objectifs
task-edit--also = une autre prise dans le même acte que le numéro — toutes, ou aucune

task-delete-short = Supprimer une tâche, dans la corbeille
task-delete-does = Supprimer une tâche : elle va dans la corbeille pour 30 jours, puis elle est supprimée pour de bon, ses notes comprises.
task-delete-example =
    { -bin } task delete 1
    { -bin } task delete 1 --also 4 --also 7
task-delete--number = le numéro de la tâche
task-delete--also = une autre prise dans le même acte que le numéro — toutes, ou aucune

trash-list-short = Lister les tâches de la corbeille
trash-list-does = Lister les tâches de la corbeille, la dernière supprimée d'abord, avec le jour où chacune part pour de bon.
trash-list-example = { -bin } trash list

trash-restore-short = Remettre une tâche de la corbeille
trash-restore-does = Remettre une tâche de la corbeille, entière : sa colonne, sa place, ses étapes, labels, liens et notes.
trash-restore-example = { -bin } trash restore 8
trash-restore--number = le numéro de la tâche

trash-purge-short = Supprimer pour de bon une tâche de la corbeille
trash-purge-does = Supprimer pour de bon une tâche de la corbeille, ses notes comprises.
trash-purge-example = { -bin } trash purge 8 --yes
trash-purge--number = le numéro de la tâche

trash-empty-short = Vider la corbeille
trash-empty-does = Supprimer pour de bon toutes les tâches de la corbeille, leurs notes comprises.
trash-empty-example = { -bin } trash empty --yes

conflict-list-short = Lister ce que les fusions ont laissé contre une règle
conflict-list-does = Lister chaque conflit : une règle que deux appareils ont cassée ensemble, comme un cycle de blocage, une tâche qui sert un objectif et un objectif en dessous, une tâche qui attend une tâche supprimée, ou qui sert un objectif supprimé. Chacun nomme ses tâches et les façons d'en sortir ; rien n'est choisi pour vous.
conflict-list-example = { -bin } conflict list

task-search-short = Chercher une tâche par n'importe quoi qu'elle porte
task-search-does = Lister toutes les tâches qui portent tout ce qui est nommé, où que ce soit parmi leurs données — ou, avec any, toutes les tâches qui en portent au moins une partie, la réponse disant alors sous matched quelles tâches chaque chose nommée a trouvées. Chaque ligne porte tous les champs, ou seulement ceux nommés. Avec une limite ou un décalage, seulement cette page de ce qui est gardé, dans l'ordre du tableau, la réponse disant sous total combien en tout, et matched ne parlant que des tâches de la page.
task-search-example =
    { -bin } task search spec
    { -bin } task search spec team --filter "column:todo"
    { -bin } task search T010 T013 --any
    { -bin } task search spec --limit 50 --offset 100
task-search--named = ce qu'il faut chercher, lu comme il est affiché
task-search--any = garder une tâche qui porte l'une des choses nommées plutôt que toutes, et dire sous matched quelles tâches chacune a trouvées
task-search--column = garder seulement les tâches de cette colonne
task-search--priority = garder seulement les tâches de cette priorité
task-search--label = garder seulement les tâches qui portent ce label ; a|b pour l'un ou l'autre, -a pour celles qui ne l'ont pas ; nommé deux fois, seulement celles qui remplissent les deux
task-search--objective = garder seulement les tâches qui servent cet objectif ou l'un de ses sous-objectifs
task-search--deadline-before = garder seulement les tâches dont l'échéance tombe ce jour ou avant
task-search--unblocked = garder seulement les tâches que rien n'arrête : aucune tâche ouverte qui les bloque, et aucune raison donnée
task-search--focus = garder seulement les tâches en focus
task-search--no-focus = garder seulement les tâches hors focus
task-search--archived = garder seulement les tâches archivées, au lieu de celles encore sur le tableau
task-search--with-archived = garder les tâches du tableau et celles qui en sont retirées
task-search--itself = garder les tâches qui servent l'objectif nommé lui-même, sans celles qui servent seulement ses sous-objectifs
task-search--fields = les champs que porte la ligne de chaque tâche dans la réponse JSON, parmi number, title, column, archived, priority, labels, blocked_by, linked, reason, deadline, estimate, time_spent, objectives, described, series, blocks, overdue, due_in, age, objective_late, dropped ; tous s'il n'est pas nommé
task-search--limit = donner au plus ce nombre de tâches, dans l'ordre du tableau, la réponse disant alors sous total combien il y en a en tout
task-search--offset = laisser d'abord de côté ce nombre de tâches, dans l'ordre du tableau, la réponse disant alors sous total combien il y en a en tout ; après la dernière, aucune tâche
task-search--filter = garder seulement ce que nomme l'expression : clé:valeur, -clé:valeur pour non, a|b pour ou, une clé seule pour un drapeau, un mot à chercher ; la référence liste les clés de cette commande

task-archive-short = Archiver une tâche, en gardant tout ce qu'elle porte
task-archive-does = Archiver une tâche. Tout ce qu'elle porte est gardé, et elle peut être désarchivée ; supprimer est autre chose.
task-archive-example =
    { -bin } task archive 1
    { -bin } task archive --filter "column:done"
task-archive--number = le numéro de la tâche
task-archive--also = une autre prise dans le même acte que le numéro — toutes, ou aucune
task-archive--column = garder seulement les tâches de cette colonne
task-archive--priority = garder seulement les tâches de cette priorité
task-archive--label = garder seulement les tâches qui portent ce label ; a|b pour l'un ou l'autre, -a pour celles qui ne l'ont pas ; nommé deux fois, seulement celles qui remplissent les deux
task-archive--objective = garder seulement les tâches qui servent cet objectif ou l'un de ses sous-objectifs
task-archive--deadline-before = garder seulement les tâches dont l'échéance tombe ce jour ou avant
task-archive--unblocked = garder seulement les tâches que rien n'arrête : aucune tâche ouverte qui les bloque, et aucune raison donnée
task-archive--focus = garder seulement les tâches en focus
task-archive--no-focus = garder seulement les tâches hors focus
task-archive--archived = garder seulement les tâches archivées, au lieu de celles encore sur le tableau
task-archive--with-archived = garder les tâches du tableau et celles qui en sont retirées
task-archive--itself = garder les tâches qui servent l'objectif nommé lui-même, sans celles qui servent seulement ses sous-objectifs
task-archive--filter = garder seulement ce que nomme l'expression : clé:valeur, -clé:valeur pour non, a|b pour ou, une clé seule pour un drapeau, un mot à chercher ; la référence liste les clés de cette commande

task-unarchive-short = Désarchiver une tâche, de retour sur le tableau
task-unarchive-does = Désarchiver une tâche : elle revient sur le tableau, telle qu'elle était.
task-unarchive-example = { -bin } task unarchive 1
task-unarchive--number = le numéro de la tâche

task-label-short = Poser un label sur chaque tâche qu'un filtre atteint
task-label-does = Poser un label sur chaque tâche que le filtre atteint, en gardant ceux que chacune porte déjà.
task-label-example = { -bin } task label sprint-12 --filter "column:done"
task-label--put = le label à poser
task-label--column = garder seulement les tâches de cette colonne
task-label--priority = garder seulement les tâches de cette priorité
task-label--label = garder seulement les tâches qui portent ce label ; a|b pour l'un ou l'autre, -a pour celles qui ne l'ont pas ; nommé deux fois, seulement celles qui remplissent les deux
task-label--objective = garder seulement les tâches qui servent cet objectif ou l'un de ses sous-objectifs
task-label--deadline-before = garder seulement les tâches dont l'échéance tombe ce jour ou avant
task-label--unblocked = garder seulement les tâches que rien n'arrête : aucune tâche ouverte qui les bloque, et aucune raison donnée
task-label--focus = garder seulement les tâches en focus
task-label--no-focus = garder seulement les tâches hors focus
task-label--archived = garder seulement les tâches archivées, au lieu de celles encore sur le tableau
task-label--with-archived = garder les tâches du tableau et celles qui en sont retirées
task-label--itself = garder les tâches qui servent l'objectif nommé lui-même, sans celles qui servent seulement ses sous-objectifs
task-label--filter = garder seulement ce que nomme l'expression : clé:valeur, -clé:valeur pour non, a|b pour ou, une clé seule pour un drapeau, un mot à chercher ; la référence liste les clés de cette commande

task-move-short = Déplacer une tâche dans l'ordre
task-move-does = Déplacer une tâche à une autre place parmi ses voisines, ou dans une autre colonne et à une place de celle-ci, en un acte — derrière une tâche d'une autre colonne, elle va dans cette colonne ; les tâches nommées sous also la suivent, l'une derrière l'autre, dans le même acte. Passée à done alors qu'une de ses étapes est encore ouverte, elle est refusée sans confirmation ; confirmée, ses étapes sont cochées avec elle.
task-move-example =
    { -bin } task move 3 --first
    { -bin } task move 3 --after 1
    { -bin } task move 3 --column todo --after 1
task-move--number = le numéro de la tâche
task-move--first = la mettre en tête de ses voisines
task-move--after = la mettre juste derrière cette tâche, dans la colonne de cette tâche
task-move--last = la mettre derrière toutes ses voisines
task-move--column = la colonne où la mettre d'abord, dans le même acte
task-move--also = une autre prise dans le même acte que le numéro — toutes, ou aucune

task-focus-short = Mettre une tâche en focus, ou dire lesquelles le sont
task-focus-does = Mettre une tâche en focus à côté de ce qui est déjà en cours, ou nommer chaque tâche en focus. Plusieurs peuvent l'être à la fois. Une tâche en backlog, todo, paused ou watching passe en tête de current en prenant le focus ; une tâche blocked est refusée tant qu'une raison ou une tâche ouverte l'arrête, et une tâche done est refusée. Chaque tâche en focus dit depuis quand dure sa session ; remettre en focus une tâche qui l'est déjà renouvelle sa session une fois passée la durée que donne la configuration.
task-focus-example =
    { -bin } task focus 3
    { -bin } task focus
task-focus--number = la tâche à mettre en focus, ou rien pour nommer chaque tâche en focus
task-focus--also = une autre prise dans le même acte que le numéro — toutes, ou aucune

task-unfocus-short = Retirer le focus d'une tâche, ou de toutes
task-unfocus-does = Retirer le focus d'une tâche et le garder sur les autres, ou de toutes quand aucun numéro n'est donné. Ne rien retirer n'est pas un échec.
task-unfocus-example =
    { -bin } task unfocus 3
    { -bin } task unfocus
task-unfocus--number = la tâche à sortir du focus, ou rien pour les sortir toutes
task-unfocus--also = une autre prise dans le même acte que le numéro — toutes, ou aucune

task-export-short = Écrire toutes les tâches dans un fichier, avec tous les objectifs
task-export-does = Écrire toutes les tâches, archivées comprises, dans un fichier JSON de votre choix, avec tous les objectifs, servis par une tâche ou non, et les vues, pour que task import les lise dans un autre tableau. Un fichier déjà présent n'est jamais écrasé.
task-export-example = { -bin } task export ~/Desktop/tasks.json
task-export--to = le fichier où écrire les tâches

task-import-short = Ajouter les tâches d'un fichier écrit par task export
task-import-does = Ajouter les tâches d'un fichier écrit par task export, comme de nouvelles tâches numérotées après celles déjà là, avec les objectifs qu'elles servent comme nouveaux objectifs et les vues après celles d'ici. Rien d'existant n'est remplacé ni fusionné : un fichier lu deux fois est ajouté deux fois, et une vue dont le nom existe ici est laissée de côté. Un fichier qui n'en est pas un, qui n'a rien à ajouter, ou dont les tâches pointent hors de lui, est refusé avant tout ajout.
task-import-example = { -bin } task import ~/Downloads/tasks.json
task-import--from = le fichier qui contient les tâches à ajouter

task-drop-short = Abandonner une tâche, finie sans être livrée
task-drop-does = Abandonner une tâche : elle va dans done, marquée abandonnée, ses étapes telles quelles. Elle sort de l'avancement de chaque objectif où elle compte, ne bloque rien, et sort d'une liste unblocked. Une occurrence de série abandonnée compte comme sautée.
task-drop-example =
    { -bin } task drop 12
    { -bin } task drop 12 --reason "le client a changé d'avis"
task-drop--number = le numéro de la tâche
task-drop--reason = pourquoi elle est abandonnée ; gardé quand elle revient

task-undrop-short = Ramener une tâche abandonnée
task-undrop-does = Ramener une tâche abandonnée dans la colonne qu'elle a quittée ; la raison de l'abandon est gardée.
task-undrop-example = { -bin } task undrop 12
task-undrop--number = le numéro de la tâche

task-skip-short = Sauter une occurrence d'une série
task-skip-does = Sauter une occurrence d'une série : elle est archivée telle quelle, notée comme sautée par sa série, et la série crée la suivante.
task-skip-example = { -bin } task skip 12
task-skip--number = le numéro de l'occurrence

step-new-short = Ajouter une étape à une tâche
step-new-does = Ajouter une étape à une tâche, derrière ses étapes : un morceau plus petit d'elle, fait ou non. Une étape n'est pas une tâche — elle n'a ni numéro, ni colonne, ni focus, ni temps à elle. Donne les étapes de la tâche.
step-new-example =
    { -bin } step new 3 "Write the spec"
    { -bin } step new 3 "Plan it" --done
step-new--number = le numéro de la tâche
step-new--title = le nom de l'étape
step-new--done = l'ajouter déjà faite

step-list-short = Nommer les étapes d'une tâche
step-list-does = Nommer les étapes d'une tâche, dans leur ordre, chacune avec sa place et si elle est faite.
step-list-example = { -bin } step list 3
step-list--number = le numéro de la tâche

step-edit-short = Cocher, décocher, renommer ou déplacer une étape
step-edit-does = Cocher une étape d'une tâche, la décocher, la renommer ou la déplacer, l'étape étant nommée par sa place dans la tâche. Donne les étapes de la tâche.
step-edit-example =
    { -bin } step edit 3 1 --done
    { -bin } step edit 3 2 --title "Write the tests first"
    { -bin } step edit 3 4 --to 1
step-edit--number = le numéro de la tâche
step-edit--step = la place de l'étape dans sa tâche, la première étant 1
step-edit--title = le nouveau nom de l'étape
step-edit--done = la cocher
step-edit--not-done = la décocher
step-edit--to = la place où elle va, la première étant 1

step-delete-short = Retirer une étape d'une tâche
step-delete-does = Retirer une étape d'une tâche, nommée par sa place dans la tâche ; celles derrière remontent d'une place. Donne les étapes de la tâche.
step-delete-example = { -bin } step delete 3 2
step-delete--number = le numéro de la tâche
step-delete--step = la place de l'étape dans sa tâche, la première étant 1

objective-new-short = Créer un objectif
objective-new-does = Créer un objectif, avec ceux de ses attributs qui sont donnés.
objective-new-example = { -bin } objective new "Ship cairn 1.0" --deadline 2026-12-01
objective-new--title = le nom de l'objectif
objective-new--desc = ce dont parle l'objectif
objective-new--state = où en est l'objectif
objective-new--priority = la priorité qu'elle porte
objective-new--label = un label qu'elle porte ; pour changer, x ou +x en ajoute un, -x en retire un, =x les remplace tous
objective-new--deadline = le jour où elle est attendue
objective-new--estimate = le temps qu'elle devrait prendre
objective-new--parent = le numéro de l'objectif sous lequel il se place, à toute profondeur ; aucun pour qu'il soit seul
objective-new--waits-on = le numéro d'un objectif qu'il attend, qui avertit quand le travail commence et ne bloque jamais ; pour changer, 6 ou +6 en ajoute un, -6 en retire un, =6 les remplace tous

objective-list-short = Lister les objectifs, tous ou certains
objective-list-does = Lister tous les objectifs, ou seulement ceux qui portent tout ce qui est nommé. Un objectif doit tout porter, pas une seule chose.
objective-list-example =
    { -bin } objective list
    { -bin } objective list --filter "state:reached"
objective-list--state = garder seulement les objectifs qui en sont là
objective-list--priority = garder seulement les objectifs de cette priorité
objective-list--label = garder seulement les objectifs qui portent ce label ; nommé deux fois, seulement ceux qui portent les deux
objective-list--filter = garder seulement ce que nomme l'expression : clé:valeur, -clé:valeur pour non, a|b pour ou, une clé seule pour un drapeau, un mot à chercher ; la référence liste les clés de cette commande

objective-show-short = Montrer ce que porte un objectif, et où il en est
objective-show-does = Montrer ce que porte un objectif, quelles tâches le servent et où il en est.
objective-show-example = { -bin } objective show 1
objective-show--number = le numéro de l'objectif

objective-report-short = Faire le bilan d'un objectif sur une période
objective-report-does = Écrire le bilan d'un objectif sur une période : où il en est, le temps passé sur ses tâches dans la période mois par mois et en tout, les tâches passées en done dans la période, et ce qui reste.
objective-report-example =
    { -bin } objective report 6 --since 2026-07-01
    { -bin } objective report 6 --since 2026-07-01 --until 2026-09-30
objective-report--number = le numéro de l'objectif
objective-report--since = le premier jour de la période
objective-report--until = le dernier jour de la période ; aujourd'hui s'il n'est pas dit

objective-edit-short = Changer ce que porte un objectif
objective-edit-does = Changer ce que porte un objectif.
objective-edit-example = { -bin } objective edit 1 --state reached
objective-edit--number = le numéro de l'objectif
objective-edit--title = le nom de l'objectif
objective-edit--desc = ce dont parle l'objectif
objective-edit--state = où en est l'objectif
objective-edit--priority = la priorité qu'elle porte
objective-edit--label = un label qu'elle porte ; pour changer, x ou +x en ajoute un, -x en retire un, =x les remplace tous
objective-edit--deadline = le jour où elle est attendue
objective-edit--estimate = le temps qu'elle devrait prendre
objective-edit--parent = le numéro de l'objectif sous lequel il se place, à toute profondeur ; aucun pour qu'il soit seul
objective-edit--waits-on = le numéro d'un objectif qu'il attend, qui avertit quand le travail commence et ne bloque jamais ; pour changer, 6 ou +6 en ajoute un, -6 en retire un, =6 les remplace tous
objective-edit--replace = un morceau de la description à changer, présent exactement une fois ; --by dit ce qui le remplace
objective-edit--by = ce qui remplace le morceau que nomme --replace ; vide le retire

objective-move-short = Déplacer un objectif dans l'ordre, ou sous un autre parent
objective-move-does = Déplacer un objectif à une autre place parmi ceux avec qui il se tient, ou sous un autre parent et à une place de celui-ci, en un acte ; un parent se déplace avec ses sous-objectifs. Derrière un autre objectif, il va sous le parent de celui-ci. Sous un parent où il serait à trois niveaux, ou avec une tâche comptée deux fois, il est refusé et rien ne bouge.
objective-move-example =
    { -bin } objective move 3 --first
    { -bin } objective move 3 --after 1
    { -bin } objective move 10 --parent 1 --last
    { -bin } objective move 13 --parent none
objective-move--number = le numéro de l'objectif
objective-move--first = la mettre en tête de ses voisines
objective-move--after = le mettre juste derrière cet objectif, sous le parent de cet objectif
objective-move--last = la mettre derrière toutes ses voisines
objective-move--parent = l'objectif sous lequel se placer, aucun pour être seul ; dernier là sauf si une place est nommée

objective-delete-short = Supprimer un objectif
objective-delete-does = Supprimer un objectif. Un objectif qui a des sous-objectifs ou porte des tâches est refusé, le refus les listant, jusqu'à ce qu'il soit dit ce que devient chacun : un sous-objectif est gardé, seul, ou supprimé ; une tâche est détachée ou supprimée. Rien n'est décidé à la place de la personne.
objective-delete-example =
    { -bin } objective delete 1 --yes
    { -bin } objective delete 4 --sub-objectives keep --tasks detach --yes
    { -bin } objective delete 4 --keep 5,7 --delete 6 --tasks delete --yes
objective-delete--number = le numéro de l'objectif
objective-delete--also = une autre prise dans le même acte que le numéro — toutes, ou aucune
objective-delete--views = ce que deviennent les vues qui nomment ce qui est supprimé : l'objectif en est retiré, une vue qui ne tient rien d'autre le gardant disparu, ou les vues supprimées
objective-delete--sub-objectives = ce que deviennent ses sous-objectifs : gardés, chacun seul, ou supprimés
objective-delete--keep = un sous-objectif gardé, seul, quoi que dise sub-objectives
objective-delete--delete = un sous-objectif supprimé, quoi que dise sub-objectives
objective-delete--tasks = ce que deviennent les tâches attachées à ce qui est supprimé : détachées, ou supprimées

objective-search-short = Chercher un objectif par n'importe quoi qu'il porte
objective-search-does = Lister tous les objectifs qui portent tout ce qui est nommé, où que chaque chose soit parmi leurs données.
objective-search-example = { -bin } objective search ship
objective-search--named = ce qu'il faut chercher, lu comme il est affiché

backup-new-short = Faire une nouvelle sauvegarde de la base telle qu'elle est
backup-new-does = Faire une nouvelle sauvegarde de la base telle qu'elle est.
backup-new-example = { -bin } backup new

backup-list-short = Lister toutes les sauvegardes
backup-list-does = Lister toutes les sauvegardes.
backup-list-example = { -bin } backup list
backup-place-short = Choisir où vont les sauvegardes, après avoir essayé le lieu
backup-place-does = Choisir où vont les sauvegardes : rien pour cet ordinateur, un dossier, s3://hôte/seau/chemin, sftp://utilisateur@hôte/chemin ou https:// pour WebDAV. Le lieu est essayé d'abord : un fichier est écrit, relu puis supprimé. La clé et le secret vont dans le trousseau, jamais dans la configuration. Avec --move, les sauvegardes déjà faites y vont aussi.
backup-place-example = { -bin } backup place s3://s3.eu-central-003.backblazeb2.com/backups/cairn --key 0035e1 --move
backup-place--to = le lieu : un dossier, s3://, sftp:// ou https:// ; rien pour cet ordinateur
backup-place--key = l'identifiant de clé S3, ou l'utilisateur WebDAV
backup-place--secret = le secret S3, ou le mot de passe WebDAV ; gardé dans le trousseau
backup-place--move = envoyer aussi les sauvegardes déjà faites
backup-place--try = seulement essayer le lieu, sans rien changer
workspace-check-short = Dire si le tableau, sa trace et chaque sauvegarde se lisent, et les chemins de retour
workspace-check-does = Dire si le tableau, sa trace et chaque sauvegarde de l'espace se lisent. Un fichier endommagé est mis de côté, intact ; la réponse nomme la dernière sauvegarde lisible et combien d'autres appareils tiennent le tableau, qui le rendent à la prochaine synchronisation. Elle nomme aussi les notes mises de côté, dans notes.orphan-<heure>, quand l'espace vient d'un autre appareil.
workspace-check-example = { -bin } workspace check

backup-show-short = Dire quand une sauvegarde a été faite et ce qu'elle contient
backup-show-does = Dire quand une sauvegarde a été faite et ce qu'elle contient.
backup-show-example = { -bin } backup show 3
backup-show--number = le numéro de la sauvegarde

backup-delete-short = Supprimer une sauvegarde
backup-delete-does = Supprimer une sauvegarde.
backup-delete-example = { -bin } backup delete 3 --yes
backup-delete--number = le numéro de la sauvegarde

backup-restore-short = Restaurer une sauvegarde, la plus récente sauf avis contraire
backup-restore-does = Restaurer une sauvegarde, la plus récente sauf avis contraire.
backup-restore-example =
    { -bin } backup restore --yes
    { -bin } backup restore 3 --yes
backup-restore--number = le numéro de la sauvegarde

migration-list-short = Nommer chaque changement de la base, appliqué ou en attente
migration-list-does = Nommer chaque changement de la base, appliqué ou en attente.
migration-list-example = { -bin } migration list

migration-show-short = Dire ce que fait un changement, et ce que fait son annulation
migration-show-does = Dire ce que fait un changement, et ce que fait son annulation.
migration-show-example = { -bin } migration show 4
migration-show--number = le numéro du changement
migration-show--from = une base v1 à lire : v1 (celle de cet espace, main pour celui par défaut), v1:main, v1:<workspace> ou v1:<path> ; rien n'est changé

migration-apply-short = Faire les changements qui manquent à la base, ou l'un d'eux
migration-apply-does = Faire les changements qui manquent à la base, ou l'un d'eux. Avec --from v1:<name>, faire d'une base v1 ce tableau vide, après qu'une copie de la base v1 est gardée dans son dossier ; --yes dit que vous êtes d'accord.
migration-apply-example =
    { -bin } migration apply
    { -bin } migration apply 4
migration-apply--number = le numéro du changement
migration-apply--from = une base v1 dont faire ce tableau, qui ne doit avoir aucune tâche : v1 (celle de cet espace, main pour celui par défaut), v1:main, v1:<workspace> ou v1:<path> ; la base v1 est seulement lue

migration-rollback-short = Défaire le dernier changement appliqué à la base
migration-rollback-does = Défaire le dernier changement appliqué à la base. Sur un tableau fait par migration apply --from v1, mettre le tableau de côté dans son dossier, pour que la base v1, jamais écrite, soit celle à utiliser de nouveau.
migration-rollback-example = { -bin } migration rollback --yes

label-list-short = Lister chaque label, avec ce qui le porte
label-list-does = Lister chaque label que porte une tâche ou un objectif, et chacun créé seul, dans l'ordre alphabétique, avec combien de tâches et combien d'objectifs le portent, tâches archivées comprises, et sur quoi il peut être posé. Si l'on dit à quoi servent les labels, seulement ceux qui peuvent y être posés.
label-list-example =
    { -bin } label list
    { -bin } label list --filter "for:objectives"
label-list--for = garder seulement les labels qui peuvent être posés sur des tâches, ou sur des objectifs
label-list--filter = garder seulement ce que nomme l'expression : clé:valeur, -clé:valeur pour non, a|b pour ou, une clé seule pour un drapeau, un mot à chercher ; la référence liste les clés de cette commande

label-new-short = Créer un label que rien ne porte encore
label-new-does = Créer un label avant qu'une tâche ou un objectif le porte, écrit de la seule façon dont un label l'est, pour les tâches, les objectifs ou les deux ; il est listé et proposé jusqu'à ce qu'il soit supprimé, porté ou non. Donne les labels existants.
label-new-example =
    { -bin } label new release-train
    { -bin } label new area --scope objectives
label-new--label = le label à créer
label-new--scope = sur quoi il peut être posé : tâches, objectifs, ou les deux, ce que sert un label que personne n'a restreint

label-colour-short = Choisir la couleur que porte un label
label-colour-does = Choisir la couleur que porte un label partout où il est dessiné, parmi rosewater, flamingo, pink, mauve, red, maroon, peach, yellow, green, teal, sky, sapphire, blue et lavender ; un label sans couleur choisie en porte une tirée de son nom. Donne les labels existants.
label-colour-example = { -bin } label colour sp26-20 peach
label-colour--label = le label à colorer
label-colour--colour = la couleur qu'il porte

label-scope-short = Dire sur quoi un label peut être posé
label-scope-does = Dire sur quoi un label peut être posé : tâches, objectifs, ou les deux, ce que sert un label que personne n'a restreint. Restreint à un seul, il est refusé tant que l'autre le porte, et le poser sur l'autre est refusé ensuite. Donne les labels existants.
label-scope-example = { -bin } label scope area objectives
label-scope--label = le label à restreindre
label-scope--scope = sur quoi il peut être posé : tâches, objectifs, ou les deux, ce que sert un label que personne n'a restreint

label-delete-short = Retirer un label de tout ce qui le porte
label-delete-does = Retirer un label de chaque tâche et de chaque objectif qui le porte, chaque changement écrit dans la trace de sa tâche. Donne les labels qui restent.
label-delete-example = { -bin } label delete sp26-20 --yes
label-delete--label = le label à retirer de tout

label-rename-short = Renommer un label sur tout ce qui le porte
label-rename-does = Renommer un label sur chaque tâche et chaque objectif qui le porte, le nouveau nom écrit de la seule façon dont un label l'est ; renommé en un label déjà là, les deux n'en font qu'un. Donne les labels existants.
label-rename-example = { -bin } label rename sp26-20 sprint-20
label-rename--label = le label à renommer
label-rename--to = le nom qu'il prend

view-list-short = Lister les vues
view-list-does = Lister chaque vue à sa place, avec ce qu'elle tient, ce qui en a disparu, et combien de tâches elle garde aujourd'hui.
view-list-example = { -bin } view list

series-list-short = Lister les séries
series-list-does = Lister chaque série, active ou arrêtée, avec sa règle, son prochain jour et ce qu'elle a fait jusqu'ici, ou seulement celles dans un état, ou qui portent chaque mot d'une recherche dans leur titre ou leur règle.
series-list-example =
    { -bin } series list
    { -bin } series list --filter "state:stopped expense"
series-list--state = garder seulement les séries dans cet état
series-list--search = garder seulement les séries qui en portent chaque mot dans leur titre ou leur règle
series-list--filter = garder seulement ce que nomme l'expression : clé:valeur, -clé:valeur pour non, a|b pour ou, une clé seule pour un drapeau, un mot à chercher ; la référence liste les clés de cette commande

series-show-short = Montrer une série, ses occurrences et ce qui lui est arrivé
series-show-does = Montrer une série : sa règle en mots et ses prochains jours, ce dont est faite sa prochaine occurrence, ce qu'elle a fait jusqu'ici, chaque jour pour lequel elle a créé une tâche ou qu'elle a manqué, tâches archivées comprises, et tout ce qui lui est arrivé, sa trace.
series-show-example = { -bin } series show 3
series-show--number = le numéro de la série, comme 3 ou ↻3, à montrer

series-edit-short = Changer une série, pour les occurrences à venir
series-edit-does = Changer ce dont est faite la prochaine occurrence d'une série — son titre, sa priorité, ses labels, ses étapes, son estimation, les objectifs qu'elle sert — sa règle, ou le jour d'où elle compte. Les occurrences déjà créées ne changent jamais ; chaque changement est écrit dans sa trace.
series-edit-example =
    { -bin } series edit 3 --title "Stand-up" --estimate 15m
    { -bin } series edit 3 --every "every tuesday 10:00"
series-edit--number = le numéro de la série, comme 3 ou ↻3, à changer
series-edit--title = le nom de ses occurrences
series-edit--priority = la priorité que portent ses occurrences
series-edit--label = un label que portent ses occurrences ; x ou +x en ajoute un, -x en retire un, =x les remplace tous
series-edit--estimate = le temps que devrait prendre chaque occurrence
series-edit--objective = le numéro d'un objectif que servent ses occurrences ; 4 ou +4 en ajoute un, -1 en retire un, =4 les remplace tous
series-edit--column = la colonne où arrivent ses occurrences : backlog, todo ou current
series-edit--steps = ses étapes, une par ligne : "[x] son titre" pour une faite, "[ ] son titre" pour une non faite ; elles remplacent ses étapes
series-edit--every = une règle de retour, en mots simples : every weekday 10:30, every other thursday 14:00, every 3 days after done, every monday 10 times, every day until 2026-12-31 ; la tâche est sa première occurrence
series-edit--after-done = compter la règle depuis le jour où la dernière est faite, plutôt que sur le calendrier
series-edit--from = le jour d'où la règle compte ; aujourd'hui s'il n'est pas dit

series-stop-short = Arrêter une série
series-stop-does = Arrêter une série : rien de plus n'est créé jusqu'à sa reprise. Son occurrence ouverte reste une tâche ouverte ordinaire, et chaque tâche qu'elle a créée reste où elle est.
series-stop-example = { -bin } series stop 3
series-stop--number = le numéro de la série, comme 3 ou ↻3, à arrêter

series-resume-short = Reprendre une série arrêtée
series-resume-does = Reprendre une série arrêtée à partir d'aujourd'hui : sans occurrence ouverte, la suivante est créée aussitôt, au premier jour de sa règle à partir d'aujourd'hui. Rien de manqué pendant l'arrêt n'est créé ni écrit comme manqué.
series-resume-example = { -bin } series resume 3
series-resume--number = le numéro de la série, comme 3 ou ↻3, à reprendre

series-delete-short = Supprimer une série, en disant ce que deviennent ses tâches
series-delete-does = Supprimer une série : sa règle et ce dont est faite sa prochaine occurrence ; sa trace reste. Refusé jusqu'à ce qu'il soit dit ce que deviennent les tâches qu'elle a créées : keep-tasks les garde toutes comme tâches ordinaires, delete-open supprime celle qui est ouverte et garde le reste, delete-tasks les supprime toutes.
series-delete-example = { -bin } series delete 3 --keep-tasks --yes
series-delete--number = le numéro de la série, comme 3 ou ↻3, à supprimer
series-delete--keep-tasks = garder chaque tâche qu'elle a créée, comme tâche ordinaire
series-delete--delete-open = supprimer l'occurrence ouverte, et garder les autres
series-delete--delete-tasks = supprimer aussi chaque tâche qu'elle a créée

trace-show-short = Montrer ce qui a été fait à une tâche
trace-show-does = Montrer tout ce qui a été fait à une tâche, du plus ancien au plus récent, avec ce dont chaque changement est parti et où il est arrivé.
trace-show-example = { -bin } trace show 1
trace-show--number = le numéro de la tâche

trace-undo-short = Défaire le dernier acte fait par cette surface
trace-undo-does = Défaire le dernier acte que vous avez fait sur cet appareil par cette surface, tant que le nœud tourne, puis ceux d'avant, un à un. C'est refusé quand ce qu'il a changé a été changé depuis, ici ou sur un autre appareil.
trace-undo-example =
    { -bin } trace undo
trace-undo--since = seulement un acte fait à ce moment ou après, en millisecondes depuis 1970 ; la fenêtre donne le moment où elle s'est ouverte

trace-redo-short = Refaire le dernier acte défait
trace-redo-does = Refaire le dernier acte que vous avez défait par cette surface, tant que vous n'avez rien fait d'autre après. C'est refusé quand ce qu'il a changé a été changé depuis.
trace-redo-example =
    { -bin } trace redo
trace-redo--since = seulement un acte défait à ce moment ou après, en millisecondes depuis 1970

trace-list-short = Lister ce qui a été fait sur une période
trace-list-does = Lister ce qui a été fait à partir d'un jour, aujourd'hui si aucun n'est donné, jusqu'à un dernier jour s'il l'est, sur toutes les tâches, chaque acte disant qui l'a fait et par quoi — ou seulement ce qu'a fait un auteur.
trace-list-example =
    { -bin } trace list
    { -bin } trace list --filter "since:2026-09-01"
    { -bin } trace list --filter "since:2026-09-29 until:2026-09-29"
    { -bin } trace list --filter "by:sam"
trace-list--since = le premier jour à regarder ; aujourd'hui s'il n'est pas dit
trace-list--until = le dernier jour à regarder, en entier ; aucune fin s'il n'est pas dit
trace-list--by = garder seulement ce qu'a fait cet auteur : un nom, un identifiant, un agent, une session Claude
trace-list--filter = garder seulement ce que nomme l'expression : clé:valeur, -clé:valeur pour non, a|b pour ou, une clé seule pour un drapeau, un mot à chercher ; la référence liste les clés de cette commande

timesheet-show-short = Dire combien de temps le travail a pris, jour par jour
timesheet-show-does = Dire combien de temps le travail a pris, jour par jour et tâche par tâche : le temps où chaque tâche était en focus, les minutes que plusieurs ont partagées réparties entre elles, et ce qui a été ajouté à la main — chacun à la minute commencée, le jour étant leur somme, sans plafond. Une période qui va au-delà d'aujourd'hui dit aussi, pour chaque jour à venir, les échéances des tâches ouvertes et les occurrences d'une série encore à faire.
timesheet-show-example =
    { -bin } timesheet show
    { -bin } timesheet show --filter "since:2026-09-01 until:2026-09-07"
timesheet-show--since = le premier jour à dire ; aujourd'hui s'il n'est pas dit
timesheet-show--until = le dernier jour à dire ; aujourd'hui s'il est omis ; un jour à venir ajoute ce qui tombe ce jour-là
timesheet-show--filter = garder seulement ce que nomme l'expression : clé:valeur, -clé:valeur pour non, a|b pour ou, une clé seule pour un drapeau, un mot à chercher ; la référence liste les clés de cette commande

timesheet-add-short = Ajouter du temps passé sur une tâche sans qu'elle soit en focus
timesheet-add-does = Ajouter du temps passé sur une tâche sans qu'elle soit en focus — une réunion, un après-midi sans focus — au jour où il a été passé. Moins que rien en retire. Donne la feuille de temps de ce jour.
timesheet-add-example =
    { -bin } timesheet add 3 1h30m
    { -bin } timesheet add 3 --on 2026-09-01 -- -30m
timesheet-add--number = la tâche sur laquelle le temps a été passé
timesheet-add--time = combien : 1h, 45m, 1h30m ; une durée sous zéro, -30m, en retire
timesheet-add--on = le jour où il a été passé ; aujourd'hui s'il n'est pas dit

config-show-short = Montrer chaque réglage en vigueur et d'où il vient
config-show-does = Montrer chaque réglage avec la valeur en vigueur et d'où elle vient : cet appareil, la personne, le tableau, ou la valeur par défaut quand aucun niveau ne la donne. Le niveau le plus précis l'emporte. Une clé que cairn ne connaît pas est montrée à part et n'a aucun effet.
config-show-example = { -bin } config show

debug-report-short = Réunir ce que le mode debug a noté dans une archive à envoyer
debug-report-does = Réunir chaque fichier que le mode debug a gardé, et un en-tête disant ce que sont maintenant cette machine et ce tableau, en une archive .tar.gz, écrite dans le dossier nommé ou le dossier courant, à envoyer à qui examine un bogue. Rien de ce qu'une personne a écrit n'y est : le mode debug masque chaque texte.
debug-report-example = { -bin } debug report
debug-report--to = le dossier où écrire l'archive ; le dossier courant s'il n'est pas dit

workspace-list-short = Lister les workspaces, celui par défaut marqué
workspace-list-does = Lister chaque workspace que connaît cet appareil, d'après son fichier d'appareil : son nom et le dossier qui tient son tableau et ses notes, celui par défaut marqué.
workspace-list-example = { -bin } workspace list

workspace-show-short = Dire quel workspace répond, et pourquoi
workspace-show-does = Dire quel workspace répond à cette commande et pourquoi — une option, l'environnement, un projet, un fichier de projet, le workspace par défaut ou home — avec le dossier et les notes qu'il utilise.
workspace-show-example =
    { -bin } workspace show
    { -bin } workspace show --workspace home

plugin-write-short = Écrire le plugin Claude Code que porte ce cairn
plugin-write-does = Écrire le plugin Claude Code que porte ce cairn, comme une marketplace d'où Claude Code installe, dans le dossier claude-plugin du dossier de données de cairn. L'écrire à nouveau remplace ce qui avait été écrit, et le serveur MCP l'écrit à nouveau chaque fois qu'une autre version de cairn l'a écrit. Son dossier opencode est le plugin d'OpenCode.
plugin-write-example = { -bin } plugin write

plugin-show-short = Dire comment installer le plugin Claude Code de la version de ce cairn
plugin-show-does = Dire les commandes qui installent, dans Claude Code, le plugin de la version de ce cairn depuis son tag sur GitHub ; la première retire un plugin d'une autre version, et est omise la première fois. Un cairn qui n'est pas une version publiée n'a pas de tag : son plugin est écrit avec cairn plugin write.
plugin-show-example = { -bin } plugin show

workspace-add-short = Nommer un workspace, un dossier qui tient un tableau et ses notes
workspace-add-does = Nommer un workspace dans le fichier d'appareil, et créer son dossier avec un dossier de notes vide. Son tableau est dans le dossier, ses notes dans le dossier notes sauf si --notes en nomme un autre ; cairn workspace use en fait celui par défaut.
workspace-add-example = { -bin } workspace add work ~/cairn/work
workspace-add--name = le nom du workspace : minuscules, chiffres et tirets
workspace-add--folder = le dossier qui tient son tableau et ses notes : absolu, ou sous ~ ; sans lui, dans le dossier de données de cairn
workspace-add--colour = la couleur qu'il porte, l'une des couleurs des labels ; sans elle, une tirée de son nom
workspace-add--here = le garder sur cet appareil seulement : il ne se synchronise pas avec vos autres appareils
workspace-add--notes = le dossier où ses notes sont écrites, celui d'un coffre par exemple : absolu, ou sous ~ ; sans lui, les notes dans son dossier

workspace-use-short = Faire d'un workspace celui par défaut
workspace-use-does = Faire d'un workspace celui par défaut, celui utilisé quand ni un flag ni l'environnement n'en nomme un autre, et dire lequel c'était.
workspace-use-example = { -bin } workspace use home
workspace-use--name = le nom du workspace

workspace-sync-short = Synchroniser un workspace avec chaque appareil, ou le garder sur cet appareil seulement
workspace-sync-does = Avec --here, garder un workspace sur cet appareil seulement : aucun appareil ne le synchronise plus, et chaque autre appareil garde sa copie telle quelle. Avec --everywhere, le synchroniser de nouveau avec chaque appareil ; chaque copie prend les changements des autres. cairn workspace list dit here pour un workspace qui ne se synchronise pas.
workspace-sync-example =
    { -bin } workspace sync work --here
    { -bin } workspace sync work --everywhere
workspace-sync--name = le nom du workspace
workspace-sync--here = le garder sur cet appareil seulement
workspace-sync--everywhere = le synchroniser avec chaque appareil

workspace-leave-short = Écarter un workspace de cet appareil, ses fichiers gardés ou supprimés
workspace-leave-does = Retirer un workspace de cet appareil pour de bon : cet appareil l'oublie, arrête de le synchroniser, et ne le reprend plus de vos autres appareils, qui le gardent et le synchronisent. Son dossier et ses notes restent sur le disque ; avec --delete, son dossier et tout ce qu'il contient sont supprimés de cet appareil. Le workspace par défaut est refusé tant qu'un autre n'est pas celui par défaut. cairn workspace take le ramène.
workspace-leave-example =
    { -bin } workspace leave work --yes
    { -bin } workspace leave work --delete --yes
workspace-leave--name = le nom du workspace
workspace-leave--delete = supprimer son dossier et tout ce qu'il contient de cet appareil
workspace-take-short = Reprendre un workspace que cet appareil a écarté
workspace-take-does = Reprendre un workspace que cairn workspace leave a écarté : cet appareil le nomme de nouveau, dans le dossier qu'il avait, et le synchronise avec vos autres appareils au tour suivant.
workspace-take-example = { -bin } workspace take work
workspace-take--name = le nom qu'il avait

workspace-forget-short = Oublier un workspace, en laissant son dossier tel quel
workspace-forget-does = Retirer un workspace du fichier d'appareil, en laissant intacts son dossier, son tableau et ses notes ; celui par défaut est refusé tant qu'un autre n'est pas devenu celui par défaut. Un dossier déplacé se nomme à nouveau avec cairn workspace add.
workspace-forget-example = { -bin } workspace forget play
workspace-forget--name = le nom du workspace
workspace-settle-short = Choisir ce que deviennent deux workspaces d'un même nom
workspace-settle-does = Deux appareils qui avaient chacun un workspace du même nom, une fois liés, gardent les deux : cet appareil montre le sien sous ce nom et l'autre sous ce nom suivi de la fin de son id, et cairn workspace list le nomme sous clashes. both garde les deux, l'autre sous le nom donné par --as, sinon le nom suivi de -2 ; merge ajoute les tâches de l'autre à celui-ci, puis oublie l'autre ; here garde celui-ci ; there garde l'autre. Chaque appareil suit ; un workspace oublié garde son dossier sur chaque appareil.
workspace-settle-example = { -bin } workspace settle home --keep merge
workspace-settle--name = le nom des deux workspaces
workspace-settle--keep = both, merge, here ou there
workspace-settle--as = le nom que prend l'autre, avec both
workspace-rename-short = Donner un autre nom à un workspace
workspace-rename-does = Donner un autre nom à un workspace, sur chaque appareil de la personne ; son dossier, ses notes et ses liens restent. Un nom qu'a un autre workspace est refusé.
workspace-rename-example = { -bin } workspace rename home-2 bureau
workspace-rename--name = le nom du workspace
workspace-rename--to = son nouveau nom

notes-move-short = Déplacer les notes d'un workspace vers le dossier qu'il nomme maintenant
notes-move-does = Déplacer les notes du workspace utilisé d'où elles étaient vers le dossier que le workspace nomme maintenant, celui qu'un coffre peut tenir ; un dossier qui tient déjà quelque chose est refusé, et rien n'est déplacé.
notes-move-example = { -bin } notes move
workspace-notes-short = Nommer le dossier où un workspace garde ses notes
workspace-notes-does = Nommer le dossier où un workspace garde ses notes, celui qu'un coffre peut tenir ; sans dossier, les notes reviennent dans le dossier du workspace. Un dossier qui contient le fichier du tableau est refusé. Les notes déjà écrites restent où elles étaient jusqu'à ce que cairn notes move les déplace.
workspace-notes-example = { -bin } workspace notes work ~/vaults/work
workspace-notes--name = le nom du workspace
workspace-notes--notes = le dossier de ses notes
notes-move--leave = laisser les notes où elles sont, et ne plus dire qu'elles y sont

view-new-short = Garder des filtres sous un nom
view-new-does = Garder sous un nom les filtres que prend task list, et une recherche, pour que task list --view les ouvre de nouveau en un acte. Un nom est un nom qu'aucune vue n'a encore, quels que soient sa casse ou ses accents, et une vue tient au moins un filtre ou une recherche. Un objectif est tenu par son numéro et un label par son nom, gardé comme label jusqu'à sa suppression, pour qu'un renommage suive. Aucune tâche ne change, et aucune trace n'est écrite.
view-new-example =
    { -bin } view new 'Home automation' --filter "objective:4"
    { -bin } view new Shopping --filter "label:shopping column:todo"
view-new--name = le nom de la vue
view-new--column = garder seulement les tâches de cette colonne
view-new--priority = garder seulement les tâches de cette priorité
view-new--label = garder seulement les tâches qui portent ce label ; a|b pour l'un ou l'autre, -a pour celles qui ne l'ont pas ; nommé deux fois, seulement celles qui remplissent les deux
view-new--objective = garder seulement les tâches qui servent cet objectif ou l'un de ses sous-objectifs
view-new--deadline-before = garder seulement les tâches dont l'échéance tombe ce jour ou avant
view-new--unblocked = garder seulement les tâches que rien n'arrête : aucune tâche ouverte qui les bloque, et aucune raison donnée
view-new--focus = garder seulement les tâches en focus
view-new--no-focus = garder seulement les tâches hors focus
view-new--archived = garder seulement les tâches archivées, au lieu de celles encore sur le tableau
view-new--with-archived = garder les tâches du tableau et celles qui en sont retirées
view-new--itself = garder les tâches qui servent l'objectif nommé lui-même, sans celles qui servent seulement ses sous-objectifs
view-new--search = garder seulement les tâches qui en portent chaque mot, où que ce soit parmi leurs données, comme cherche task search
view-new--filter = garder seulement ce que nomme l'expression : clé:valeur, -clé:valeur pour non, a|b pour ou, une clé seule pour un drapeau, un mot à chercher ; la référence liste les clés de cette commande

view-show-short = Montrer ce qu'une vue tient et garde
view-show-does = Montrer ce qu'une vue tient, ce qui en a disparu, combien de tâches elle garde sur combien, et les tâches hors d'elle qui bloquent, attendent ou sont liées à une tâche qu'elle garde, chacune une fois.
view-show-example = { -bin } view show "Home automation"
view-show--view = le nom de la vue, à montrer

view-edit-short = Renommer une vue, changer ses filtres ou la déplacer
view-edit-does = Renommer une vue, changer les filtres qu'elle tient, ou la déplacer à une autre place, les autres suivant. Un filtre nommé prend la place de celui que tenait la vue, et nommé vide le retire ; ce qui n'est pas nommé reste. Aucune tâche ne change, et aucune trace n'est écrite.
view-edit-example =
    { -bin } view edit Shopping --name Groceries --filter "label:shopping label:garden"
    { -bin } view edit Groceries --place 1
view-edit--view = le nom de la vue, à changer
view-edit--name = le nom qu'il prend
view-edit--place = la place où elle va, à partir de 1
view-edit--column = garder seulement les tâches de cette colonne
view-edit--priority = garder seulement les tâches de cette priorité
view-edit--label = garder seulement les tâches qui portent ce label ; a|b pour l'un ou l'autre, -a pour celles qui ne l'ont pas ; nommé deux fois, seulement celles qui remplissent les deux
view-edit--objective = garder seulement les tâches qui servent cet objectif ou l'un de ses sous-objectifs
view-edit--deadline-before = garder seulement les tâches dont l'échéance tombe ce jour ou avant
view-edit--unblocked = garder seulement les tâches que rien n'arrête : aucune tâche ouverte qui les bloque, et aucune raison donnée
view-edit--focus = garder seulement les tâches en focus
view-edit--no-focus = garder seulement les tâches hors focus
view-edit--archived = garder seulement les tâches archivées, au lieu de celles encore sur le tableau
view-edit--with-archived = garder les tâches du tableau et celles qui en sont retirées
view-edit--itself = garder les tâches qui servent l'objectif nommé lui-même, sans celles qui servent seulement ses sous-objectifs
view-edit--search = garder seulement les tâches qui en portent chaque mot, où que ce soit parmi leurs données, comme cherche task search
view-edit--filter = garder seulement ce que nomme l'expression : clé:valeur, -clé:valeur pour non, a|b pour ou, une clé seule pour un drapeau, un mot à chercher ; la référence liste les clés de cette commande

view-delete-short = Supprimer une vue
view-delete-does = Supprimer une vue, les vues après elle remontant d'une place. Aucune tâche, aucun objectif ni label ne change, et aucune trace n'est écrite.
view-delete-example = { -bin } view delete Groceries
view-delete--view = le nom de la vue, à supprimer

config-set-short = Donner une valeur à un réglage, à un niveau
config-set-does = Donner à un réglage une valeur qu'il prend, à un niveau : device, person ou board. Sans --level, le niveau le plus large que la clé permet est utilisé. Le changement s'applique aussitôt, sur chaque surface. Une valeur que la clé ne prend pas est refusée avec son nom.
config-set-example = { -bin } config set pages.time hidden
config-set--key = la clé, pointée sous sa table : pages.time, window.theme, focus.session
config-set--value = la valeur, comme la clé la prend : un mot, true ou false, une durée, un jour, un nombre, un chemin
config-set--level = le niveau : device, person ou board

config-unset-short = Retirer un réglage d'un niveau
config-unset-does = Retirer un réglage d'un niveau, pour que le niveau suivant ou la valeur par défaut s'applique de nouveau. Sans --level, le niveau le plus large que la clé permet est utilisé.
config-unset-example = { -bin } config unset pages.time
config-unset--key = la clé, pointée sous sa table : pages.time, window.theme, focus.session
config-unset--level = le niveau : device, person ou board

upgrade-short = Mettre la dernière version de cairn à la place de celle-ci
upgrade-does = Prendre la dernière version de cairn sur GitHub, vérifier son archive avec le SHA256SUMS de la version, et mettre son binaire à la place du cairn qui a été lancé. Tout ce qui lance cairn depuis là lance le nouveau : le terminal, l'application Mac, et un cairn mcp serve déjà lancé, à son prochain appel. Sa place est essayée avant que rien ne soit téléchargé, et une place qui ne peut pas être écrite est refusée. Un cairn déjà le plus récent est laissé tel quel ; un cairn construit depuis ses sources, ou installé par Homebrew, est laissé à qui le maintient. Avec --json il donne from, to et binary ; le plus récent donne déjà to égal à from.
upgrade-example =
    { -bin } upgrade
    { -bin } upgrade --json

device-list-short = Lister les appareils de ce tableau
device-list-does = Lister les appareils qui synchronisent ce tableau, et quand chacun a été vu pour la dernière fois.
device-list-example = { -bin } device list

device-pair-short = Créer un ticket pour ajouter un appareil
device-pair-does = Créer un ticket d'appairage, montré comme un QR code et comme un lien. Il marche 10 minutes, une fois.
device-pair-example = { -bin } device pair

device-recover-short = Reprendre votre travail sur un nouvel appareil avec les mots de récupération
device-recover-does = Reprendre vos espaces depuis votre serveur sur un nouvel appareil, avec vos 24 mots de récupération, quand aucun de vos appareils ne reste pour l'ajouter. Donnez d'abord le serveur.
device-recover-example = { -bin } device recover
device-recover--words = les 24 mots de récupération, dans leur ordre
device-join-short = Rejoindre un tableau avec un ticket
device-join-does = Rejoindre le tableau que nomme un ticket d'appairage, et le synchroniser sur cet appareil.
device-join-example = { -bin } device join cairn:ticket...
device-join--ticket = le ticket d'appairage, comme un lien ou le texte du QR code

device-remove-short = Retirer un appareil
device-remove-does = Retirer un de vos appareils. Il arrête de synchroniser aussitôt, et la clé avec laquelle vos appareils scellent change : il ne peut pas lire ce qui suit ; ce qu'il contient reste sur lui.
device-remove-example = { -bin } device remove "Ana's phone"
device-remove--device = le nom de l'appareil

lock-set-short = Mettre ou changer le mot de passe d'un espace
lock-set-does = Mettre ou changer le mot de passe de l'espace. Il est demandé au démarrage du nœud et après cairn lock close. Vos mots de récupération l'ouvrent aussi : faites-les d'abord.
lock-set-example = { -bin } lock set
lock-set--password = le nouveau mot de passe
lock-remove-short = Enlever le mot de passe d'un espace
lock-remove-does = Enlever le mot de passe de l'espace. Sa clé retourne dans le trousseau de cet appareil.
lock-remove-example = { -bin } lock remove
lock-close-short = Verrouiller un espace maintenant
lock-close-does = Verrouiller l'espace maintenant. Rien ne le montre jusqu'à ce que son mot de passe ou vos mots de récupération l'ouvrent.
lock-close-example = { -bin } lock close
lock-open-short = Ouvrir un espace verrouillé
lock-open-does = Ouvrir l'espace verrouillé avec son mot de passe, demandé au terminal.
lock-open-example = { -bin } lock open
lock-open--password = le mot de passe de l'espace
lock-recover-short = Ouvrir un espace verrouillé avec les mots de récupération
lock-recover-does = Ouvrir l'espace verrouillé avec vos 24 mots de récupération, quand son mot de passe est perdu. Puis mettez un nouveau mot de passe.
lock-recover-example = { -bin } lock recover
lock-recover--words = les 24 mots de récupération, dans leur ordre
recovery-new-short = Faire les 24 mots de récupération
recovery-new-does = Faire une nouvelle clé de récupération et montrer ses 24 mots, une fois. Notez-les, et gardez-les loin de vos appareils. Les mots faits avant ne servent plus.
recovery-new-example = { -bin } recovery new
recovery-show-short = Dire quand les mots de récupération ont été faits
recovery-show-does = Dire quand les mots de récupération ont été faits, ou qu'aucun ne l'a été.
recovery-show-example = { -bin } recovery show
recovery-check-short = Vérifier les mots de récupération
recovery-check-does = Vérifier que les 24 mots notés sont les mots de récupération. Ils sont demandés au terminal.
recovery-check-example = { -bin } recovery check
recovery-check--words = les 24 mots de récupération, dans leur ordre
sync-show-short = Dire si le tableau est à jour
sync-show-does = Dire si cet appareil est à jour, en envoi ou hors ligne, et quand chaque autre appareil a été vu.
sync-show-example = { -bin } sync show

node-status-short = Dire si le nœud tourne
node-status-does = Dire si le nœud de cette personne tourne, et depuis quand.
node-status-example = { -bin } node status

node-stop-short = Arrêter le nœud
node-stop-does = Arrêter le nœud de cette personne. Toute surface le relance.
node-stop-example = { -bin } node stop
node-stop--all = fermer aussi les fenêtres et le systray : cairn quitte
workspace-link-short = Lier un dossier de projet à un workspace
workspace-link-does = Lier un dossier de projet à un workspace : cairn lancé dans ce dossier, ou en dessous, utilise ce workspace.
workspace-link-example = { -bin } workspace link work ~/code/cairn
workspace-link--name = le nom du workspace
workspace-link--folder = le dossier de projet

# The groups of commands, and the command line itself.

cairn-about = cairn — les repères qui montrent le chemin où vous êtes
cairn--workspace = le workspace qu'utilise cette commande, quoi que dise l'environnement
cairn--yes = confirmer, car ceci perd du travail, atteint tout ce qu'atteint un filtre, ou coche les étapes d'une tâche passée en done
cairn--stdin = - le lit sur l'entrée standard
cairn-examples = Exemples :
group-task = Créer, lister, montrer, changer et supprimer des tâches
group-step = Créer, lister, changer et supprimer les étapes d'une tâche
group-objective = Créer, lister, montrer, changer et supprimer des objectifs
group-backup = Créer, lister, montrer, restaurer et supprimer des sauvegardes de la base
group-migration = Lire et défaire ce qui a été fait à la forme de la base
group-label = Lister chaque label, et en supprimer ou renommer un sur tout ce qui le porte
group-view = Garder les filtres d'une liste sous un nom, et les lister, montrer, changer et supprimer
group-series = Lister, montrer, changer, arrêter, reprendre et supprimer les séries par lesquelles les tâches reviennent
group-trace = Lire ce qui a été fait à une tâche, ou sur une période
group-timesheet = Dire combien de temps le travail a pris, jour par jour, et ajouter ce qui a été fait sans focus
group-trash = Vider la corbeille des tâches supprimées
group-conflict = Voir ce que deux appareils ont changé contre une règle
group-config = Montrer et changer les réglages, et d'où vient chacun
group-debug = Réunir ce que le mode debug a noté, à envoyer avec un bug
group-workspace = Lister, ajouter, utiliser, montrer et oublier les workspaces, chacun un dossier qui tient un tableau et ses notes
group-plugin = Écrire le plugin Claude Code que porte ce cairn
group-notes = Déplacer les notes d'un workspace
group-device = Lister, appairer, rejoindre et retirer les appareils de cette personne
group-sync = Dire ce que cet appareil a envoyé et reçu
group-node = Lancer le nœud, dire s'il tourne, et l'arrêter
group-anchor = Faire tourner l'ancrage de votre serveur : il garde le travail scellé de deux appareils, et écrit le lien à leur donner
anchor-forget-short = Libérer la place d'un appareil que vous n'avez plus
anchor-forget--device = la clé de l'appareil, telle que l'ancrage la liste
group-gui = Ouvrir la fenêtre
gui--task = la tâche à ouvrir
group-tray = Montrer la tâche en focus dans la barre de menus, tant que le nœud tourne
node--socket = Le socket où le nœud répond ; celui de la personne s'il n'est pas dit
fixtures-short = Remplir le workspace utilisé avec du travail crédible
fixtures-example =
    cairn fixtures
    cairn fixtures --from board.json
fixtures--from = un fichier exporté par cairn pour le remplir, à la place de celui fourni
fixtures--notify = fait attendre trois sessions, pour voir les notifications : une permission, une question, rien de demandé ; celles faites avant partent
completion-short = Écrire le script de complétion d'un shell
completion-example =
    cairn completion zsh > ~/.zfunc/_cairn
completion--shell = le shell
cairn--json = répondre en JSON, sur la sortie standard, refus compris
cairn--debug = écrire ce que demande cette exécution dans le journal de débogage, pour cairn debug report
mcp-instructions = La description d'une tâche dit ce qu'est la tâche ; ce qui a été fait ou décidé dessus va dans ses notes, jamais dans sa description. Ses notes sont le dossier que task_show nomme comme son contexte : une entrée datée, YYYY-MM-DD-<subject>.md, pour chaque travail, et summary.md, réécrit en entier, pour où en est la tâche.
group-mcp = Répondre à un agent par MCP
group-agent = Lister les sessions Claude en cours, leur répondre, les lier à une tâche et en lancer une
group-lock = Mettre, ouvrir, fermer et retirer le mot de passe d'un workspace
group-recovery = Créer, montrer et vérifier les 24 mots de récupération
mcp-serve-short = Répondre à un agent par MCP, sur l'entrée et la sortie standard
mcp-serve-example =
    cairn mcp serve --access write
mcp-serve--access = jusqu'où l'agent peut aller : read, write ou full

agent-list-short = Lister les sessions Claude en cours dans ce workspace
agent-list-does = Lister les sessions d'agent de cette machine : les sessions Claude en cours, et les sessions que nomme agent report. Chacune dit si elle est liée au workspace utilisé — elle tient une de ses tâches, ou tourne dans un dossier lié à lui — et ce qu'elle fait : elle travaille, elle attend la personne, elle est inactive, inconnue quand une session qui travaille ne dit rien pendant agents.silent, ou terminée pendant 5 minutes après sa fin. Chacune dit la tâche qu'elle tient, sa branche, son modèle et son contexte, et le terminal où elle tourne. Une session lancée dans un terminal et une session lancée dans Claude Desktop s'affichent de la même façon.
agent-list-example = { -bin } agent list
agent-list--listening = dire qu'une fenêtre écoute les permissions que demandent les sessions, pendant les 10 secondes qui suivent

agent-report-short = Dire l'état d'une session d'agent
agent-report-does = Dire ce que fait une session d'agent : working, waiting, idle ou done. Un hook ou l'agent lui-même la lance ; la page Agents et agent list la montrent. Un rapport dont le seq est inférieur ou égal au dernier n'est pas gardé. Une session working qui ne dit rien pendant agents.silent est montrée unknown ; une session done quitte la page 5 minutes après. L'état reste sur cette machine : il n'est pas synchronisé.
agent-report-example = { -bin } agent report 7f3a2c working --agent codex --seq 12 --message "Lance les tests"
agent-report--session = la session, par l'id que lui donne son agent ; - lit le session_id du JSON qu'un hook reçoit sur l'entrée standard
agent-report--state = ce qu’elle fait : working, waiting, idle ou done
agent-report--agent = l'agent qui la fait tourner : claude, codex…
agent-report--seq = un nombre qui croît à chaque rapport ; un plus ancien n'est pas gardé
agent-report--message = ce qu’elle fait, en quelques mots

agent-go-short = Mettre au premier plan le terminal d'une session Claude
agent-go-does = Mettre au premier plan le terminal où tourne une session Claude : iTerm2, Terminal et Ghostty sur macOS, kitty sur Linux. Un autre terminal, un éditeur ou Claude Desktop est refusé, avec la commande qui reprend la session dans un terminal à soi.
agent-go-example = { -bin } agent go a3f9c1
agent-go--session = la session, par son id ou ses 6 premiers caractères

agent-start-short = Lancer une session Claude dans un terminal
agent-start-does = Lancer claude dans un nouvel onglet ou une nouvelle fenêtre d'un terminal installé, dans un dossier. Avec une tâche, claude est invité à y travailler, et le skill cairn lie la session à elle.
agent-start-example = { -bin } agent start --folder ~/code/cairn --terminal iTerm2 --task 12
agent-start--folder = le dossier où travaille la session
agent-start--terminal = le terminal où elle tourne
agent-start--task = la tâche sur laquelle elle est invitée à travailler
agent-start--worktree = la démarrer dans un worktree à elle, sur une branche nommée d'après le titre de la tâche (git.on true)

agent-terminals-short = Nommer les terminaux où lancer une session Claude
agent-terminals-does = Nommer les terminaux installés sur cette machine où agent start ouvre une session : iTerm2, Terminal et Ghostty sur macOS, Ghostty, kitty et gnome-terminal sur Linux.
agent-terminals-example = { -bin } agent terminals

agent-tie-short = Lier une session Claude à une tâche
agent-tie-does = Lier une session Claude en cours à une tâche, comme le fait son hook quand elle en met une en focus : l'entrée de la tâche qu'elle tenait est libérée, une entrée qui dit comment la reprendre est écrite dans les notes de la tâche, et la tâche passe en focus. Avec un titre, la tâche est d'abord créée.
agent-tie-example =
    { -bin } agent tie a3f9c1 --task 12
    { -bin } agent tie a3f9c1 --title "Regarder les redémarrages du pod"
agent-tie--session = la session, par son id ou ses 6 premiers caractères
agent-tie--task = la tâche à laquelle la lier
agent-tie--title = le titre d'une tâche créée pour l'y lier

agent-ask-short = Demander à la fenêtre une permission, ou les réponses aux questions, que demande une session de Claude Code, Codex ou OpenCode
agent-ask-does = Lancé par le hook PermissionRequest du plugin Claude Code, et par son hook PreToolUse quand Claude pose des questions, avec la demande sur l'entrée standard ; aussi par le hook PermissionRequest de Codex, et par le plugin OpenCode. Tant que agents.permissions est actif et qu'une fenêtre écoute, la demande y attend une réponse — autoriser, refuser, ou autoriser pour de bon dans les réglages du projet ou de l'utilisateur, ou une option choisie pour chaque question — et la réponse est écrite pour l'agent. Sinon, ou dès que la fenêtre n'écoute plus, rien n'est écrit et le terminal demande.
agent-ask-example = { -bin } agent ask --request - < request.json
agent-ask--request = le PermissionRequest, ou le PreToolUse d'AskUserQuestion, que Claude Code passe à son hook, en JSON

agent-answer-short = Répondre à la permission, ou aux questions, que demande une session Claude
agent-answer-does = Répondre à la permission qu'une session Claude demande à la fenêtre : allow, deny, always-project pour l'autoriser pour de bon dans les réglages du projet, ou always-user dans ceux de l'utilisateur. Répondre aux questions qu'elle pose avec --choice, une fois par question dans leur ordre : le libellé de l'option choisie, les libellés joints par des virgules quand une question en prend plusieurs.
agent-answer-example =
    { -bin } agent answer a3f9c1d2-… allow
    { -bin } agent answer a3f9c1d2-… --choice Postgres --choice "Tests, Docs"
agent-answer--session = la session qui demande, par son id
agent-answer--answer = allow, deny, always-project ou always-user, pour une permission
agent-answer--choice = pour des questions : l'option choisie pour chacune, dans leur ordre, ses libellés joints par des virgules quand elle en prend plusieurs
