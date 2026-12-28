# Audit architectural d’Ambre

**Date :** 28 décembre 2026  
**Dépôt :** https://github.com/ambre-suite/ambre  
**Branche de référence :** `main`  
**Commit audité :** `367bcd834bc47e5300abfdec7c61c3591bce25d4` — *Record second MVP architecture prerequisite*  
**Branche de restitution :** `audit/architecture-2026-12-28`  
**Périmètre :** les 31 crates du workspace, leurs frontières, leurs consommateurs, les principaux flux et les garanties documentées.

---

## 1. Synthèse exécutive

### Verdict général

**L’architecture générale d’Ambre est cohérente. Je ne constate pas de surarchitecture généralisée.**

La plupart des briques sophistiquées répondent à des contraintes réelles :

- séparation des domaines de confiance E2EE ;
- synchronisation distribuée et validation des memberships ;
- fonctionnement WASM multi-workers ;
- collaboration CRDT ;
- réactivité du thread UI ;
- isolation des codecs de formats non fiables ;
- interopérabilité bureautique ;
- rendu graphique et typographique ;
- tests de bout en bout dans un navigateur.

Fusionner ces briques pour réduire le nombre de crates ou de couches serait souvent une régression.

Les problèmes les plus significatifs sont concentrés sur quelques frontières :

1. **Logic / applications :** Murmure suit encore un chemin de dispatch et d’effets distinct, alors que le runtime commun est maintenant un prérequis MVP.
2. **Canvas / fondations de vue :** Canvas contient des responsabilités qui ne nécessitent pas le GPU et que les applications consomment directement.
3. **Core / Client Core :** l’extraction des types exclusivement clients est incomplète.
4. **Bus :** quelques vocabulaires applicatifs restent dans le crate de transport.
5. **Logic / Prose :** Logic utilise des fonctions internes de Prose pour traiter les pièces jointes de Murmure.
6. **Convert :** une instance de chaque module est également chargée dans Logic, alors que les conversions sont exécutées dans Converter Thread et que cette instance Logic n’est jamais appelée en production.
7. **Crypto / Client Core :** une dépendance de Crypto vers Client Core existe pour une contrainte de type utilisée essentiellement par les fixtures.

Ces problèmes appellent des corrections ciblées, pas une refonte.

### Les choix à préserver

| Brique | Décision |
|---|---|
| Sync / Crypto / CRDT | Conserver les frontières |
| Serveur relais / SFU | Conserver les processus séparés |
| Call Worker | Conserver l’isolation WASM |
| Bus / Protocol | Ne pas fusionner |
| Modèles métier des quatre applications | Ne pas uniformiser |
| OPC et modèles intermédiaires de formats | Conserver |
| Primitives | Conserver le driver rustc |
| Belt | Conserver le harness d’intégration navigateur |
| Core | Conserver un crate commun, compléter l’extraction ciblée |

### Changements prioritaires

| Priorité | Sujet | Effort estimé | Bénéfice |
|---|---|---:|---|
| MVP | Runtime commun Logic pour les quatre applications | L | Un seul dispatch, un seul contrat d’effets et un routage par ressource |
| MVP | View / Text / Theme indépendants du GPU | M/L | Frontières cohérentes et dépendances plus légères |
| Avant MVP si possible | Déplacer le vocabulaire Grid hors de Bus | S | Bus redevient propriétaire des contrats de transport |
| Avant MVP si possible | Déplacer le nettoyage média hors de Prose | S | Supprimer une dépendance applicative incorrecte |
| Avant MVP si possible | Supprimer l’instance Converter inutilisée dans Logic | M | Moins de compilation, d’instanciation et de mémoire |
| Avant MVP si possible | Supprimer Crypto → Client Core | XS | Dépendances orientées dans le bon sens |
| Après ou pendant MVP | Compléter Core → Client Core | M | Fondations plus lisibles et séparation client/serveur |
| À mesurer | Gate primitives sur les fondations | S | Réduire la fenêtre de régression architecturale |

Les efforts sont des tailles relatives, pas des estimations calendaires.

---

## 2. Périmètre et méthode

### 2.1 Sources examinées

L’audit a porté sur :

- le workspace Cargo et les manifests des 31 crates ;
- les dépendances directes des principales fondations ;
- les API publiques et les types d’enveloppe ;
- les consommateurs et les chemins de dispatch ;
- les états applicatifs et les effets ;
- les flux d’ouverture et de synchronisation ;
- les mécanismes de vérification des clés ;
- le chargement et l’exécution des modules de conversion ;
- les frontières du rendu ;
- les tests unitaires, d’intégration et navigateur ;
- les specs d’architecture, de bus, de budget et de testing.

Les scénarios suivis en priorité :

- ouverture d’un document ;
- réception d’un update distant ;
- traitement d’une commande applicative ;
- envoi d’une pièce jointe Murmure ;
- chargement et exécution d’un codec ;
- appel média et transfert vers le SFU.

### 2.2 Limites de l’audit

**Aucun build, test Cargo, benchmark ou profilage n’a été exécuté pendant cet audit.**

Les mesures citées proviennent des budgets et des résultats documentés dans le dépôt. Elles n’ont pas été reproduites indépendamment.

L’audit est une revue architecturale du code et des contrats, pas un audit cryptographique formel ni une revue ligne par ligne de chaque algorithme métier.

Les conclusions distinguent :

- **Fait observé :** comportement ou dépendance visible dans le code ;
- **Interprétation :** conséquence architecturale ;
- **Recommandation :** action proposée ;
- **Confiance :** niveau de certitude de la conclusion.

---

## 3. Carte de l’architecture observée

### 3.1 Runtime navigateur

L’instance principale regroupe :

- le thread UI ;
- le thread Logic ;
- le Converter Thread.

Les vues applicatives utilisent les contrats de Bus et les primitives de rendu. Logic orchestre les états métier et les effets. Converter Thread exécute les opérations coûteuses de conversion et certaines tâches de copie.

### 3.2 Workers isolés

**Sync Worker**

- réseau ;
- WebSocket et requêtes de service ;
- clés documentaires ;
- chiffrement et déchiffrement ;
- validation des memberships ;
- synchronisation CRDT ;
- persistance chiffrée.

**Call Worker**

- clés des pistes audio/vidéo ;
- chiffrement et déchiffrement des chunks ;
- générations et compteurs nécessaires à la sécurité des nonces.

Ces workers sont des frontières de confiance, pas seulement des moyens de paralléliser le calcul.

### 3.3 Conversion

Les modules de conversion sont des artefacts WASM distincts par famille.

- Sync récupère le module et vérifie son digest.
- Logic conserve le module et organise les travaux.
- Converter Thread instancie le module qui exécutera effectivement le codec.
- Le module ne reçoit aucune capacité hôte : ses imports sont refusés ou remplacés par des fonctions qui trap.
- Chaque module possède sa propre mémoire linéaire.

### 3.4 Backend

- Server : relais aveugle, REST, persistance, authentification et stockage.
- SFU : admission et forwarding média.
- Call Worker : chiffrement de bout en bout des pistes.

Cette séparation correspond à des responsabilités, des secrets et des profils de charge différents.

---

## 4. Fiches architecturales détaillées

## 4.1 ambre-core

**Responsabilité observée :** types fondamentaux, identifiants, rôles de payload, secrets, types métier partagés, unités et contrats transversaux.

**Consommateurs :** presque tout le workspace, notamment Bus, Protocol, Logic, Sync, Server, SFU et les applications.

**Invariants protégés :**
- identifiants typés ;
- rôles de données ;
- secrets et données confidentielles ;
- types de domaine partagés ;
- contrats stables entre workers et serveur.

**Abstractions et couches :** le crate regroupe des types sans embarquer les services qui les manipulent. Sa taille ou son nombre de modules ne constitue pas un défaut.

**Problèmes observés :**

Plusieurs familles sont exclusivement clientes ou applicatives. Les recherches de consommateurs pour des types tels que FontSize, TextOffset, MonthDay, ConverterFamily, RgbaPixels, SealedRowBytes, PlaintextContainer, ClipboardBytes, BodyParagraph, CellHAlign et ParagraphLook ne montrent pas d’usage côté Server, SFU ou Protocol.

Exemples de familles à examiner :
- font ;
- calendar ;
- text_offset ;
- zoom, scale et unités de présentation ;
- body, paragraph et cell ;
- conversion ;
- rôles de payload propres aux opérations client.

La frontière Core / Client Core est donc incomplète.

**Nuances importantes :**

- Le module space ne doit pas être déplacé en bloc : Px<Image> est utilisé par Protocol pour la taille d’avatar.
- Les marqueurs du conteneur .ambre sont explicitement documentés comme restant dans Core.
- PayloadKind est une abstraction ouverte ; les rôles clients peuvent être étudiés séparément, sans déplacer le conteneur générique.
- Les types réellement partagés avec le relais, le protocole ou la SFU doivent rester dans Core.

**Simplifications envisageables :**
- établir une matrice de consommateurs par module ;
- déplacer uniquement les familles exclusivement clientes vers Client Core ;
- conserver les types génériques et les rôles explicitement partagés ;
- ne pas créer de micro-crates.

**Risques d’une simplification :**
- déplacer une unité utilisée par Protocol ;
- casser les implémentations de PayloadKind et Becomes ;
- introduire une dépendance circulaire ;
- confondre partage entre applications clientes et partage avec le serveur.

**Verdict :** Conserver, compléter l’extraction ciblée.

**Confiance :** Moyenne à élevée.

**Preuves :**
- crates/ambre-core/src/lib.rs
- crates/ambre-core/src/font.rs
- crates/ambre-core/src/space.rs
- crates/ambre-core/src/text_offset.rs
- crates/ambre-core/src/payload.rs
- crates/ambre-client-core/src/lib.rs
- crates/ambre-protocol, usage de Px<Image> pour AVATAR_EDGE

## 4.2 ambre-client-core

**Responsabilité observée :** fondations exclusivement client : fichiers, conteneurs, locale, préférences, dictionnaires, invitations, interop et erreurs client.

**Consommateurs :** applications, Logic, Sync, Chrome et commandes UI.

**Invariants protégés :** le serveur, la SFU et le protocole ne dépendent pas de cette fondation.

**Problèmes observés :**

Le crate est cohérent. Il n’est pas nécessaire de le découper en petits crates.

Une dépendance incorrecte existe cependant dans l’autre sens : Crypto dépend de Client Core uniquement pour ContainerFile dans file_digest.

**Simplifications envisageables :**
- supprimer cette dépendance de Crypto en faisant accepter à file_digest un buffer ou un type AsRef<[u8]> ;
- poursuivre l’extraction ciblée depuis Core.

**Risques :** perdre une restriction de type qui garantit aujourd’hui que le digest est calculé sur un conteneur. Cette restriction peut être conservée au niveau du consommateur.

**Verdict :** Conserver, compléter Core → Client Core.

**Confiance :** Élevée.

**Preuves :**
- crates/ambre-client-core/src/lib.rs
- crates/ambre-client-core/src/docfile.rs
- crates/ambre-crypto/src/hash.rs
- crates/ambre-crypto/Cargo.toml

## 4.3 ambre-bus

**Responsabilité observée :** contrats IPC UI ↔ Logic et Logic ↔ Sync, service plane, queues, outboxes et routage typé.

**Consommateurs :** App, Logic, Sync et les applications.

**Invariants protégés :**
- enveloppes fermées ;
- ordre des commandes ;
- backpressure ;
- classification lossless/lossy ;
- absence d’attente bloquante sur le thread UI ;
- séparation entre commandes de contenu et opérations de service.

**Abstractions et couches :**

Port, Feed, Lane, Outbox et conduit ne sont pas de simples wrappers autour d’un channel.

La queue lock-free et sa Doorbell répondent aux contraintes du navigateur. Lane garantit que plusieurs vues qui partagent une queue partagent aussi une seule file intermédiaire, évitant les réordonnancements.

RestCommand et RestEvent sont le contrat interne de service entre Logic et Sync. Ce ne sont ni le protocole réseau ni une future API programmatique.

**Problèmes observés :**

ambre-bus/src/app/grid.rs contient CellPos, CellRect, MergeSpan, Row, Col et preset_edges.

Ces types sont partagés par Trame et Prose. Ils représentent un vocabulaire applicatif, pas un contrat de transport. Le commentaire de ambre-bus/src/lib.rs reconnaît qu’il s’agit d’un vocabulaire qui n’a pas encore été déplacé.

La réexportation de text_offset avec un commentaire citant ambre-canvas est également obsolète : Canvas ne dépend pas de Bus dans son manifest actuel.

**Simplifications envisageables :**
- déplacer app/grid vers ambre-client-core ;
- conserver app/murmure, dont les types sont des données de service partagées entre Sync et Logic ;
- conserver les queues et outboxes ;
- supprimer le ChannelPlane lorsque le runtime commun sera réalisé.

**Risques :**
- déplacer grid dans Core sans vérifier ses consommateurs ;
- supprimer ChannelPlane avant que les commandes Murmure soient intégrées au sum commun ;
- fusionner Bus et Protocol.

**Verdict :** Conserver, déplacer Grid et faire évoluer le plan de contenu dans le cadre du chantier MVP.

**Confiance :** Élevée.

**Preuves :**
- crates/ambre-bus/src/lib.rs
- crates/ambre-bus/src/app/grid.rs
- crates/ambre-bus/src/app/murmure.rs
- crates/ambre-bus/src/content.rs
- crates/ambre-bus/src/conduit.rs
- crates/ambre-bus/src/outbox.rs
- crates/ambre-bus/src/plane.rs
- crates/ambre-bus/src/logic.rs

## 4.4 ambre-protocol

**Responsabilité observée :** contrats réseau WebSocket, signalisation et messages partagés entre client, serveur et SFU.

**Consommateurs :** Sync, Server, SFU et Bus pour la réutilisation de types de signalisation.

**Invariants protégés :**
- vocabulaire réseau unique ;
- types sérialisés stables ;
- absence de dépendance vers Bus ;
- messages opaques pour le contenu documentaire ;
- séparation de la signalisation média et de la synchronisation documentaire.

**Problèmes observés :** aucun recouvrement architectural significatif avec Bus n’a été démontré.

**Simplifications envisageables :** aucune.

**Risques d’une simplification :** fusionner le contrat réseau avec les messages IPC exposerait des détails internes et couplerait les workers au protocole.

**Verdict :** Conserver.

**Confiance :** Élevée.

**Preuves :**
- crates/ambre-protocol/src/lib.rs
- crates/ambre-protocol/src/ws.rs
- crates/ambre-protocol/src/signaling.rs
- crates/ambre-bus/src/call.rs

## 4.5 ambre-logic

**Responsabilité observée :** orchestration centrale des applications, des ressources, des effets et des communications avec Sync et l’UI.

**Consommateurs :** App, Sync et les quatre applications.

**Invariants protégés :**
- un point central de traitement des commandes ;
- coordination des ressources ;
- contrôle des accès ;
- interprétation des effets ;
- distribution des événements.

**Problèmes observés :**

### Deux modèles de dispatch

Les documents passent par AppCommand / AppEvent et DocState.

Murmure passe par ChannelPlane, ChannelCommand et SpaceCommand, avec un runtime et une propagation d’effets distincts.

Le modèle métier de Murmure est légitimement différent. En revanche, la duplication des mécanismes de dispatch et d’effets ne l’est pas nécessairement.

### Dépendance Logic → Prose

dispatch.rs importe les fonctions picture::stripped et webp::stripped de Prose pour nettoyer les métadonnées des pièces jointes Murmure.

C’est une fuite de responsabilité : Logic traite une pièce jointe Murmure à l’aide de détails internes de Prose.

### Exception Prose dans tell_view

state.rs connaît ProseEvent::TextChanged et ProseEvent::Synced pour différer leur livraison jusqu’au layout.

Cette exception protège un ordre d’événements réel. Elle ne doit pas être supprimée sans préserver cette garantie. Elle peut être réexaminée dans le contrat d’effets commun.

### Runtime Murmure générique

Murmure::Runtime<D> utilise D uniquement pour produire UiEvent<D, Murmure>. Le code indique que le runtime ne construit aucune variante de D.

Cette dépendance générique sert à satisfaire l’enveloppe de transport, pas le modèle métier de Murmure.

**Simplifications envisageables :**
- un AppCommand et AppEvent fermés, incluant Murmure ;
- une identité de ressource typée Document / Channel / Space ;
- une seule frontière de dispatch ;
- un contrat d’effets commun interprété par Logic ;
- des handlers et états applicatifs toujours distincts ;
- des effets applicatifs typés lorsque nécessaire.

Le nettoyage média peut rejoindre une fondation média client existante, probablement Client Core, sans créer un nouveau crate par défaut.

**Risques :**
- ajouter Murmure à DocState ;
- utiliser un DocumentId fictif pour un Channel ou un Space ;
- imposer à Murmure le snapshot/replay/compaction des documents ;
- convertir les effets en un enum générique qui perd les types applicatifs ;
- déplacer la logique d’autorisation des ressources vers Logic sans faits fournis par l’application propriétaire.

**Verdict :** Conserver et simplifier les frontières de dispatch et d’effets dans le cadre du MVP.

**Confiance :** Élevée.

**Preuves :**
- crates/ambre-logic/src/app.rs
- crates/ambre-logic/src/doc_state.rs
- crates/ambre-logic/src/dispatch.rs
- crates/ambre-logic/src/state.rs
- crates/ambre-murmure/src/logic/runtime/effect.rs
- crates/ambre-murmure/src/logic/runtime/mod.rs

## 4.6 ambre-murmure

**Responsabilité observée :** modèle de messagerie, agrégats Channel/Space, messages, segments, threads, présence et commandes propres à Murmure.

**Consommateurs :** Logic, App, Sync via les contrats de service, UI Murmure.

**Invariants protégés :**
- un canal peut regrouper plusieurs documents ;
- un espace a sa propre identité et son propre cycle de vie ;
- les memberships et les permissions de canal/espace sont distincts des rôles documentaires ;
- la persistance et la restauration sont propres à Murmure.

**Problèmes observés :**
- le runtime est adapté au bus par un paramètre générique D qui n’est pas un concept métier ;
- les commandes d’espace ne suivent pas encore le même contrat de classification que les commandes de canal ;
- le runtime et ses effets suivent un chemin séparé de Logic.

MurmureCommand implémente déjà Mutation. SpaceCommand ne l’implémente pas, et ChannelPlane n’impose pas cette contrainte à son type SpaceCommand.

**Simplifications envisageables :**
- intégrer les commandes et événements dans les sums communs ;
- laisser Logic envelopper les effets Murmure ;
- supprimer le générique de transport lorsque le contrat commun le permet.

**Risques :** toute tentative d’uniformiser ChannelState, SpaceState et DocState.

**Verdict :** Conserver le modèle métier distinct, intégrer le runtime commun.

**Confiance :** Élevée.

**Preuves :**
- crates/ambre-murmure/src/message/command.rs
- crates/ambre-murmure/src/message/space.rs
- crates/ambre-murmure/src/message/plane.rs
- crates/ambre-murmure/src/logic/runtime/state.rs
- crates/ambre-murmure/src/logic/runtime/effect.rs

## 4.7 ambre-sync / ambre-crypto / ambre-crdt

**Responsabilité observée :**
- Sync : réseau, sessions, memberships, clés, synchronisation et persistance chiffrée.
- Crypto : primitives cryptographiques et opérations sur les clés.
- CRDT : intégration typée de Loro.

**Consommateurs :** Sync, Logic, applications, Call Worker et Server selon les contrats.

**Invariants protégés :**
- le serveur ne déchiffre pas les documents ;
- une clé distante n’est acceptée qu’après validation ;
- les updates ne sont pas appliqués avant leur snapshot parent ;
- les séquences et auteurs sont vérifiés ;
- les clés et le réseau restent dans Sync ;
- Loro n’est pas embarqué dans le relais.

**Abstractions et couches :**

Le parcours d’ouverture dans updates/open.rs combine membres, journal signé, chaîne de clés, vérification de la clé, snapshot et reprise locale.

key_vouch produit un type Vouched uniquement après sept contrôles. Cette frontière est excellente : le résultat n’est pas un booléen libre que l’appelant pourrait ignorer.

membership_log, chain, key_vouch et document protègent des invariants distincts.

La quarantaine des updates est bornée en nombre et en mémoire : 1 000 updates et 32 Mio par document.

**Problèmes observés :**

Crypto dépend de Client Core uniquement pour ContainerFile dans file_digest. Le seul appelant de production identifié est le driver de fixtures. Cette dépendance peut être supprimée sans toucher aux primitives cryptographiques.

**Simplifications envisageables :** supprimer cette dépendance ; aucune fusion de Sync, Crypto ou CRDT.

**Risques :** simplifier key_vouch, membership_log ou quarantine ferait courir un risque de sécurité ou de correction distribuée.

**Verdict :** Conserver les frontières ; supprimer la dépendance Crypto → Client Core.

**Confiance :** Élevée.

**Preuves :**
- crates/ambre-sync/src/updates/open.rs
- crates/ambre-sync/src/updates/inbound.rs
- crates/ambre-sync/src/membership_log/
- crates/ambre-sync/src/key_vouch.rs
- crates/ambre-sync/src/document.rs
- crates/ambre-sync/src/pipeline/
- crates/ambre-crypto/src/hash.rs
- crates/ambre-crdt/src/lib.rs

## 4.8 ambre-primitives

**Responsabilité observée :** contrôle architectural statique et sémantique du workspace.

**Consommateurs :** CI, développeurs et scripts de vérification.

**Invariants protégés :**
- newtypes ;
- chemins de données sensibles ;
- frontières entre crates ;
- types de messages ;
- usage des commandes ;
- interdiction de certains accès ou appels ;
- vérification des alias et des macros après résolution par rustc.

**Abstractions et couches :**

Le driver utilise rustc_driver dans un workspace séparé. Il collecte des faits typés, puis le binaire principal les confronte aux règles et allowlists.

Plusieurs règles nécessitent la résolution réelle des types. Les tests montrent que le driver reconnaît des alias, renommages, réexports et macros.

**Problèmes observés :**
- dépendance aux API internes de rustc ;
- toolchain nightly et composants rustc-dev / llvm-tools ;
- workspace et target directory séparés ;
- règles de nature différente regroupées dans le même outil ;
- le mode --changed ne recompilant pas les dépendants, certaines régressions sémantiques ne sont détectées que par la passe complète quotidienne.

**Simplifications envisageables :**
- conserver le driver pour les règles sémantiques ;
- garder les vérifications Cargo metadata, manifests et fichiers dans des scripts ordinaires ;
- lancer le contrôle complet lorsqu’un changement touche une fondation à fort rayon d’impact.

**Risques :** remplacer le driver par des regex ferait perdre la résolution des alias et des macros.

**Verdict :** Conserver. Améliorer le ciblage CI, pas supprimer le driver.

**Confiance :** Élevée.

**Preuves :**
- crates/ambre-primitives/src/
- crates/ambre-primitives/driver/
- crates/ambre-primitives/src/boundaries/
- crates/ambre-primitives/src/newtypes.rs
- crates/ambre-primitives/src/commands.rs
- justfile
- tests du driver sur alias, réexportations et macros

## 4.9 ambre-belt

**Responsabilité observée :** harness d’intégration navigateur et tests de parcours utilisateur.

**Consommateurs :** CI et développeurs.

**Invariants protégés :**
- comportement réel du navigateur ;
- intégration des workers ;
- réseau, relay, stockage et UI ;
- parcours de collaboration complets.

**Problèmes observés :** le crate rassemble plusieurs familles de tests, mais elles partagent le même besoin : exécuter le produit dans un environnement réel.

**Simplifications envisageables :** aucune scission démontrée.

**Risques :** déplacer les tests dans chaque application ferait perdre les parcours multi-crates et multi-workers.

**Verdict :** Conserver.

**Confiance :** Élevée.

**Preuves :**
- crates/ambre-belt/Cargo.toml
- crates/ambre-belt/src/lib.rs
- tests navigateur Murmure, Trame, Prose, Toile, Call, Relay et TLS

## 4.10 ambre-canvas / ambre-draw / ambre-chrome

**Responsabilité observée :**
- Draw : géométrie, peinture et interface indépendante du renderer.
- Canvas : runtime GPU, surface, textures, frame loop.
- Chrome : composants DOM et chrome applicatif.

**Consommateurs :** App et les quatre applications.

**Invariants protégés :**
- les applications dessinent via DrawSurface ;
- App possède le renderer concret ;
- Chrome reste indépendant des applications ;
- le GPU n’est pas une dépendance nécessaire des fondations de vue.

**Problèmes observés :**

Canvas contient également :
- view, busy, anchor, intent, perf ;
- text_cache, text_shape, text_fit ;
- editor et text_input ;
- theme.

Trame, Toile et Murmure dépendent de Canvas pour ces types génériques. Prose n’a pas cette dépendance directe.

App est le seul endroit où WgpuSurface, GpuState et FrameHost sont naturellement nécessaires.

**Simplifications envisageables :**
- View : événements d’entrée, repaint, busy-state, plumbing de vue ;
- Text : shaping, layout, cache, mesure, éditeur ;
- Theme : palettes et design tokens ;
- Canvas : initialisation GPU, renderer, ressources et runtime de frame.

Draw reste indépendant du renderer.

Text ne doit pas dépendre de Draw. Draw peut consommer les contrats typographiques de Text. La migration doit éviter une dépendance circulaire autour de Parley, GlyphRun, Layout et TextBuilder.

**Risques :**
- déplacer mécaniquement des fichiers sans examiner leurs dépendances ;
- créer trois crates qui ne font que réexporter des types ;
- faire dépendre Text de Draw ;
- déplacer des types de frame réellement GPU dans View.

**Verdict :** Scinder les responsabilités selon les deux chantiers MVP, sans scission mécanique.

**Confiance :** Élevée.

**Preuves :**
- crates/ambre-canvas/src/view.rs
- crates/ambre-canvas/src/busy.rs
- crates/ambre-canvas/src/text_cache.rs
- crates/ambre-canvas/src/editor.rs
- crates/ambre-canvas/src/theme.rs
- crates/ambre-draw/src/surface.rs
- crates/ambre-draw/src/shaping.rs
- crates/ambre-app/src/host/view.rs
- manifests de Trame, Toile, Murmure et Prose

## 4.11 ambre-convert et formats

**Responsabilité observée :** ABI de conversion, chargement des modules WASM, modèles intermédiaires et codecs.

**Consommateurs :** Logic, Sync, applications et modules de conversion.

**Invariants protégés :**
- modules chargés à la demande ;
- digest vérifié ;
- aucun accès implicite aux capacités hôtes ;
- mémoire linéaire isolée ;
- codecs non présents dans le téléchargement initial ;
- limites de taille et de durée.

**Abstractions justifiées :**

OPC fournit une archive et des bornes de sécurité communes aux formats OOXML. ODF réutilise l’archive, mais garde son propre package.

DOCX, ODT, XLSX, PPTX et PDF ont des modèles ou codecs distincts. Les modèles sont nécessaires pour mapper les applications vers les formats sans embarquer les codecs dans Main.

Le regroupement Office est raisonnable avec les mesures documentées : 394 Ko Brotli pour un budget de 900 Ko. Images est à 286 Ko pour 300 Ko : sa marge est faible.

**Problème observé : double instanciation**

converting.rs conserve une instance Converter dans Logic.

converter_thread.rs instancie une autre copie, qui exécute effectivement les conversions.

ProseState::handle_conversion reçoit une référence Converter mais précise que le module ne s’exécute pas sur le thread appelant. La recherche des appels de production à Converter::convert montre l’exécution dans Converter Thread.

La spec de budget documente elle-même que l’instance Logic n’est pas appelée et conserve essentiellement sa mémoire initiale.

**Interprétation :** l’instance Logic est une prévalidation coûteuse, mais son invariant n’est pas clairement démontré. Elle compile et instancie le module une seconde fois, conserve de la mémoire et duplique l’état Ready.

**Simplification envisageable :**
- remplacer l’instance Logic par un état de module prêt ;
- faire répondre Converter Thread par Loaded / LoadFailed, ou laisser le premier travail porter le résultat de chargement ;
- supprimer le reset mémoire de l’instance Logic si elle n’exécute aucun module ;
- conserver les tests de refus et de reprise.

**Risques :**
- changer le moment où une erreur de chargement est rapportée ;
- perdre la gestion des commandes en attente ;
- oublier les scénarios de respawn du worker.

**Verdict :** Conserver l’architecture de modules et le Converter Thread ; simplifier l’instance Logic.

**Classification :** Surarchitecture probable pour l’instance Logic, pas pour le système de conversion.

**Confiance :** Élevée sur la duplication, moyenne sur sa suppression immédiate.

**Preuves :**
- crates/ambre-convert/src/loader.rs
- crates/ambre-logic/src/converting.rs
- crates/ambre-logic/src/converter_thread.rs
- crates/ambre-sync/src/converter.rs
- scripts/converter_build.py
- scripts/converter_boundary.py
- specs/1-Foundations/ambre-spec-budgets.md
- tests de respawn et de refus de modules

**Autres observations :**
- Converter Thread exécute aussi CopyTask. C’est cohérent pour un worker d’offload CPU, mais son nom est désormais plus étroit que sa responsabilité.
- Plusieurs commentaires disent encore que les codecs tournent dans Logic. Ils doivent être alignés sur le chemin réel.
- ProseForm dépend du modèle DOCX sans dépendre de son codec. C’est acceptable tant que cette dépendance représente réellement le sous-ensemble Word commun ; à réexaminer si d’autres formats nécessitent des sémantiques divergentes.

## 4.12 ambre-app

**Responsabilité observée :** composition du produit, host navigateur, FrameHost, registre des vues, switchboard et intégration des workers.

**Consommateurs :** toutes les applications et les workers.

**Invariants protégés :**
- une boucle de frame commune ;
- une seule composition des vues ;
- une gestion des queues et des événements ;
- une orchestration des appels et des notifications.

**Problèmes observés :**

AppView est déjà un sum fermé qui inclut Trame, Prose, Toile et Murmure. Le host UI est donc déjà commun.

ViewFanOut ne route cependant que Main et Child(Document). Sa liste lost ne peut représenter que des DocumentId.

MurmureMirror traite les événements Murmure dans le shell, et les ressources Channel/Space n’ont pas le même routage explicite que les documents.

**Simplifications envisageables :**
- faire évoluer le routage vers une identité de ressource typée ;
- conserver AppView et le host commun ;
- garder les comportements spécifiques de Murmure dans son view/relay.

**Risques :** confondre l’unification du host avec l’unification des modèles métier.

**Verdict :** Conserver le rôle de composition root ; étendre le routage dans le chantier MVP.

**Confiance :** Élevée.

**Preuves :**
- crates/ambre-app/src/lib.rs
- crates/ambre-app/src/host/view.rs
- crates/ambre-app/src/switchboard.rs
- crates/ambre-app/src/murmure_mirror.rs
- crates/ambre-app/src/host/murmure.rs

## 4.13 Server / SFU / Call

**Responsabilité observée :**
- Server : relais, authentification, REST, stockage et persistance ;
- SFU : admission, transport et forwarding média ;
- Call : chiffrement et déchiffrement des chunks.

**Consommateurs :** clients et infrastructure de déploiement.

**Invariants protégés :**
- le serveur ne détient pas les clés de contenu ;
- la SFU ne voit que des paquets chiffrés ;
- Call Worker possède les clés des pistes ;
- les générations et nonces sont gérés dans le worker isolé.

**Problèmes observés :** aucune raison de scinder davantage le serveur ou de fusionner la SFU.

Server ne dépend pas de Crypto, CRDT ou Client Core. Il utilise des primitives de signature pour ses propres tokens et admissions, ce qui ne lui donne pas les capacités de déchiffrement du contenu.

SFU vérifie les admissions avec une clé publique. Call Worker ne possède pas de socket réseau.

**Simplifications envisageables :** aucune.

**Risques :** fusionner Call avec Logic ou Sync augmenterait le périmètre mémoire des clés.

**Verdict :** Conserver les trois frontières.

**Confiance :** Élevée.

**Preuves :**
- crates/ambre-server/Cargo.toml
- crates/ambre-server/src/main.rs
- crates/ambre-server/src/state.rs
- crates/ambre-sfu/Cargo.toml
- crates/ambre-sfu/src/admit.rs
- crates/ambre-sfu/src/forward.rs
- crates/ambre-call/src/state.rs
- crates/ambre-call/src/worker.rs

## 4.14 Crates de support

### ambre-commands

Registre de commandes UI partagé par menus, raccourcis, toolbars et command palette. Il ne remplace pas AppCommand et ne doit pas être fusionné avec les commandes IPC.

**Verdict :** Conserver.  
**Confiance :** Élevée.  
**Preuves :** crates/ambre-commands/src/lib.rs et manifests des applications.

### ambre-metrics

Contrats métriques communs à Server et SFU, avec labels fermés. Cette contrainte évite les labels arbitraires et la cardinalité incontrôlée.

**Verdict :** Conserver.  
**Confiance :** Élevée.  
**Preuves :** crates/ambre-metrics/src/lib.rs.

---


## 4.15 Index des 31 crates du workspace

Cette matrice complète les fiches détaillées. Les responsabilités et consommateurs sont ceux observés dans les manifests et les points d’entrée ; les verdicts ne signifient pas que chaque module interne a fait l’objet d’une revue exhaustive.

| Crate | Responsabilité et consommateurs observés | Simplification / risque | Verdict / confiance |
|---|---|---|---|
| ambre-core | Types fondamentaux, IDs, payloads, domaines partagés ; tout le workspace | Compléter l’extraction des familles exclusivement clientes, sans déplacer les contrats partagés | Conserver / moyenne-élevée |
| ambre-client-core | Types et services exclusivement client ; apps, Logic, Sync, Chrome | Retirer les dépendances inverses depuis Crypto ; ne pas micro-scinder | Conserver / élevée |
| ambre-bus | IPC, queues, outboxes, service plane ; App, Logic, Sync | Déplacer app/grid ; supprimer ChannelPlane après runtime commun | Simplifier les frontières / élevée |
| ambre-protocol | Messages réseau et signalisation ; Sync, Server, SFU | Aucune fusion avec Bus | Conserver / élevée |
| ambre-logic | Orchestration des ressources, commandes et effets ; App, apps, Sync | Runtime commun, retrait de la fuite Logic → Prose | Simplifier / élevée |
| ambre-sync | Réseau, clés, memberships, synchronisation et stockage ; App et Logic | Ne pas fusionner avec Crypto ou CRDT | Conserver / élevée |
| ambre-crypto | Primitives cryptographiques ; Sync et Call Worker | Supprimer Crypto → Client Core si file_digest peut accepter les bytes directement | Conserver / élevée |
| ambre-crdt | Intégration typée de Loro ; applications et Sync | Ne pas l’introduire dans Server ou Core | Conserver / élevée |
| ambre-primitives | Driver rustc et règles architecturales ; CI | Garder les règles sémantiques dans rustc ; améliorer l’escalade du mode --changed | Conserver / élevée |
| ambre-belt | Tests d’intégration navigateur ; CI | Pas de scission par application démontrée | Conserver / élevée |
| ambre-canvas | Renderer GPU et runtime de frame, mais aussi fondations View/Text/Theme | Extraire les fondations non GPU | Scinder les responsabilités / élevée |
| ambre-draw | Géométrie, peinture, DrawSurface ; apps, Canvas, PDF | Coordonner l’extraction Text sans cycle Draw ↔ Text | Conserver / élevée |
| ambre-chrome | Composants DOM et chrome partagé ; App et applications | Pas de dépendance vers Canvas à introduire | Conserver / élevée |
| ambre-convert | ABI, loader et moteurs de conversion par features ; Logic et modules WASM | Supprimer ou remplacer l’instance Logic inutilisée | Simplifier localement / élevée |
| ambre-opc | Archive et package OOXML, archive partagée avec ODF ; codecs bureautiques | Ne pas extraire Archive dans un nouveau crate sans bénéfice mesuré | Conserver / élevée |
| ambre-docx | Modèle Word et codec DOCX ; ProseForm et module Office | Garder le codec désactivé dans Main | Conserver / élevée |
| ambre-odt | Codec OpenDocument Text et mapping Word ; module Office | Préserver son package ODF distinct | Conserver / élevée |
| ambre-xlsx | Modèle workbook et codec XLSX ; Trame et module Office | Ne pas embarquer le codec dans Main | Conserver / élevée |
| ambre-pptx | Modèle deck et codec PPTX ; Toile et module Office | Ne pas embarquer le codec dans Main | Conserver / élevée |
| ambre-prose-form | Forme intermédiaire Prose / mapping Word ; Prose et codecs | Surveiller la dépendance au modèle DOCX si le modèle devient plus général que Word | Conserver / moyenne |
| ambre-pdf | Backend PDF implémentant DrawSurface ; module PDF | Mettre à jour les commentaires de thread ; pas de fusion avec Canvas | Conserver / élevée |
| ambre-trame | Modèle de tableur, formules, CRDT et UI ; Logic et App | Retirer la dépendance Canvas quand View/Text/Theme sont extraits | Conserver / élevée |
| ambre-prose | Modèle documentaire, pagination, édition et UI ; Logic et App | Déplacer les helpers média partagés hors de Prose | Conserver / élevée |
| ambre-toile | Modèle tableau blanc, géométrie, index spatial et UI ; Logic et App | Retirer la dépendance Canvas pour les fondations non GPU | Conserver / élevée |
| ambre-murmure | Runtime de messagerie, Channel/Space, messages et UI ; Logic et App | Garder son modèle distinct, intégrer dispatch et effets communs | Conserver / élevée |
| ambre-app | Composition root, host navigateur, FrameHost, AppView et switchboard | Étendre le routage aux ressources Channel/Space, sans créer un second host | Conserver / élevée |
| ambre-call | Worker WASM de chiffrement média ; App et SFU via transport | Préserver l’isolation des clés | Conserver / élevée |
| ambre-server | Relais aveugle, REST, auth, DB, Redis, S3 ; déploiement serveur | Pas de justification à scinder les routes en crates | Conserver / élevée |
| ambre-sfu | Admission et forwarding média ; déploiement SFU | Garder le processus indépendant du relais | Conserver / élevée |
| ambre-metrics | Contrats métriques fermés ; Server et SFU | Pas de duplication significative observée | Conserver / élevée |
| ambre-commands | Registre de commandes UI ; Chrome et applications | Ne pas confondre avec AppCommand IPC | Conserver / élevée |

### Dérives documentaires à corriger

Plusieurs commentaires décrivent un état antérieur ou une frontière différente de celle observée :

- ambre-core/src/payload.rs décrit encore le décodage de RgbaPixels comme exécuté dans Logic, alors que le chemin de production passe par Converter Thread.
- ambre-convert/src/loader.rs et ambre-pdf décrivent certains chargements/exécutions comme étant dans Logic, sans distinguer l’instance de prévalidation de l’instance exécutée par Converter Thread.
- Le commentaire de ConverterFamily::Office décrit une famille ISO/IEC 29500 alors que le module regroupe également ODT et ODS.
- ambre-logic/src/doc_state.rs annonce Murmure comme futur DocState alors que Murmure a volontairement un modèle Channel/Space distinct.
- La documentation d’AppView parle d’un registre de vues documentaires alors qu’il contient aussi la page Murmure.
- ambre-server/Cargo.toml décrit sha2 comme déjà apporté par ambre-crypto, alors que Server ne dépend pas de Crypto.
- ambre-bus/src/lib.rs cite Canvas comme consommateur de sa réexportation text_offset, mais Canvas ne dépend pas de Bus.

Ces corrections sont peu coûteuses et évitent que les commentaires deviennent des arguments architecturaux erronés.

## 5. Scénarios de bout en bout

## 5.1 Ouverture d’un document

Chemin observé :

1. UI envoie une commande par Bus.
2. Logic ouvre ou retrouve la ressource documentaire.
3. Logic demande à Sync d’ouvrir la session.
4. Sync récupère les informations de membership et les clés.
5. membership_log et chain établissent les faits nécessaires.
6. key_vouch vérifie la clé distante.
7. Le snapshot et les updates sont ouverts par le pipeline.
8. Logic reçoit l’état exploitable et construit le DocState.
9. Les événements rejoignent la vue par le switchboard.

Les conversions de types et les étapes de sécurité ont un rôle identifiable. Je ne recommande pas de les fusionner.

## 5.2 Update distant

Chemin observé :

1. réception réseau ;
2. vérification de séquence et d’auteur ;
3. vérification du signataire et de la disponibilité du snapshot parent ;
4. mise en quarantaine si nécessaire ;
5. ouverture cryptographique et validation ;
6. distribution vers Logic ;
7. application par l’état applicatif propriétaire ;
8. événement UI.

La quarantaine n’est pas une abstraction redondante : elle protège l’ordre causal et la disponibilité du parent.

## 5.3 Envoi d’une pièce jointe Murmure

Chemin observé :

1. Murmure émet UploadFile ;
2. Logic traite l’effet ;
3. dispatch.rs utilise picture::stripped et webp::stripped de Prose ;
4. le fichier est envoyé par le chemin média partagé ;
5. Sync et le relais traitent le contenu chiffré.

Le passage par Prose n’apporte pas de garantie propre à Murmure. C’est une mauvaise frontière.

## 5.4 Conversion

Chemin observé :

1. Sync récupère le module et vérifie son digest ;
2. Logic reçoit les bytes ;
3. converting.rs charge une instance Converter dans Logic ;
4. le module est transmis à Converter Thread ;
5. Converter Thread instancie sa propre copie ;
6. le codec s’exécute dans son propre espace mémoire ;
7. le résultat revient par ticket à Logic.

La quatrième et la cinquième étapes sont nécessaires pour l’offload. La troisième est la duplication à justifier ou supprimer.

## 5.5 Appel média

Chemin observé :

1. l’UI demande l’ouverture ou la participation à un appel ;
2. les clés de pistes sont transférées au Call Worker ;
3. Call chiffre/déchiffre les chunks ;
4. la SFU vérifie l’admission et relaie les paquets ;
5. la terminaison de l’appel efface l’état de clés.

Cette séparation est une frontière de confiance nécessaire.

---

## 6. Classification des constats

| Constat | Classification | Confiance |
|---|---|---|
| Sync / Crypto / CRDT séparés | Nécessaire | Élevée |
| Key Vouch et Vouched | Nécessaire | Élevée |
| Quarantaine des updates | Nécessaire | Élevée |
| Server / SFU / Call séparés | Nécessaire | Élevée |
| Bus / Protocol séparés | Nécessaire | Élevée |
| Outbox / Lane / conduit | Nécessaire | Élevée |
| Modules WASM de conversion | Nécessaire | Élevée |
| Instance Converter inutilisée dans Logic | Surarchitecture probable | Moyenne à élevée |
| Core contenant des familles client-only | Mauvaise frontière probable | Moyenne |
| Grid dans Bus | Mauvaise frontière | Élevée |
| Nettoyage média de Murmure dans Prose | Mauvaise frontière | Élevée |
| Canvas contenant View/Text/Theme | Bonne abstraction, mauvaise implémentation | Élevée |
| Deux mécanismes d’effets document/Murmure | Bonne abstraction, mauvaise implémentation | Élevée |
| ProseForm dépendant du modèle DOCX | À approfondir | Moyenne |
| Gate primitives limité à --changed | À mesurer / risque CI | Élevée |

Aucune preuve ne justifie une refonte générale ni la suppression d’une grande famille de crates.

---

## 7. Synthèse finale et priorisation

### 7.1 À conserver sans changement structurel

- ambre-protocol ;
- ambre-crdt ;
- ambre-sync ;
- ambre-crypto, après suppression de sa dépendance Client Core ;
- ambre-server ;
- ambre-sfu ;
- ambre-call ;
- ambre-opc ;
- ambre-docx, ambre-odt, ambre-xlsx, ambre-pptx ;
- ambre-pdf ;
- ambre-commands ;
- ambre-metrics ;
- ambre-belt ;
- ambre-primitives ;
- les modèles métier distincts des quatre applications.

### 7.2 Simplifications à faible risque

1. Déplacer ambre-bus/src/app/grid.rs vers Client Core.
2. Déplacer le nettoyage des métadonnées image vers une fondation média client, sans dépendance vers Prose.
3. Supprimer la dépendance ambre-crypto → ambre-client-core.
4. Corriger les commentaires obsolètes sur les threads et les frontières.
5. Aligner les statuts des stories Bus avec le nouveau périmètre MVP.

### 7.3 Changements structurels justifiés

**A. Runtime applicatif commun**

Réaliser les exigences du chantier MVP :

- AppCommand / AppEvent incluent Murmure ;
- identité de ressource typée Document / Channel / Space ;
- dispatch commun dans Logic ;
- contrat d’effets commun ;
- routage de vues par ressource ;
- lifecycle coordonné par Logic ;
- autorisation alimentée par les faits propres à chaque application ;
- persistance exprimée par effets communs, sans uniformiser snapshot/replay/compaction.

Murmure conserve ChannelState, SpaceState, ses memberships et sa politique de persistance.

**B. Fondations de vue indépendantes du GPU**

Extraire View, Text et Theme en fonction des dépendances réelles. Canvas ne doit plus être la fondation générique dont les applications dépendent pour des types qui ne nécessitent pas le renderer.

**C. Core / Client Core**

Compléter l’extraction avec une matrice de consommateurs. Ne pas créer de micro-crates.

**D. Instance Converter dans Logic**

Remplacer la prévalidation par une confirmation de chargement du worker ou par une gestion d’erreur au premier travail. Supprimer l’instance inutilisée et son budget mémoire si aucun autre consommateur n’est démontré.

### 7.4 Problèmes à corriger avant MVP

- Le dispatch et les effets Murmure ne passent pas encore par le contrat commun.
- Le routage UI ne possède pas de cible générique pour Channel et Space.
- Canvas reste propriétaire de fondations qui ne nécessitent pas le GPU.
- Logic dépend d’une implémentation interne de Prose pour un traitement Murmure.

### 7.5 Sujets à reporter après MVP

- API programmatique publique ;
- toute abstraction créée uniquement pour cette API future ;
- éventuelle séparation supplémentaire des codecs ;
- découpage plus fin de Core ;
- refonte de l’outillage de tests ;
- optimisation du dispatch dynamique sans mesure ;
- évolution des frontières serveur/SFU.

### 7.6 Mesures à réaliser

1. Comparer le temps de chargement d’un module avec et sans l’instance Logic.
2. Mesurer la mémoire réelle conservée par les deux instances.
3. Mesurer les temps de conversion et la latence des commandes Logic pendant les conversions.
4. Mesurer le coût de build avant/après extraction View/Text/Theme.
5. Vérifier les tailles WASM après extraction, sans présumer d’un gain de téléchargement.
6. Évaluer une passe primitives complète sur les changements Core, Bus, Protocol, Crypto et Sync.
7. Mesurer les temps de build incrémental de converter_build.py.

### 7.7 Fausses bonnes idées à éviter

- Fusionner Bus et Protocol.
- Fusionner Sync et Crypto.
- Introduire Loro dans Core ou Server.
- Ajouter Murmure à DocState.
- Transformer Channel et Space en faux documents.
- Imposer le même modèle de session et de persistance aux quatre applications.
- Fusionner tous les codecs dans Main.
- Supprimer le Converter Thread au motif que WASM est déjà isolé.
- Supprimer le Call Worker ou déplacer ses clés dans Logic.
- Remplacer le driver rustc par des regex.
- Scinder Core en micro-crates.
- Scinder Server en un crate par famille de routes.
- Ajouter une nouvelle couche uniquement pour préparer l’API programmatique post-MVP.

---

## 8. Coûts et contraintes mesurés dans le dépôt

Les chiffres ci-dessous sont les mesures documentées dans les specs, pas des mesures reproduites pendant cet audit.

- Test native : environ 10 min 40 à froid et 4,9 Gio de disque selon le commentaire du justfile.
- Test de simulation : environ 311 secondes dans les mesures documentées.
- Mutation testing : 5 311 mutants, avec des shards annoncés entre 47 et 73 minutes.
- Modules Office : 394 Ko Brotli pour un budget de 900 Ko.
- Modules Images : 286 Ko Brotli pour un budget de 300 Ko.
- Converter Thread : limite d’in-flight, délais par famille, reset mémoire à 64 Mio et respawn borné.
- Instance Logic : seuil documenté de 16 Mio, mais aucun appel de conversion de production identifié dans cette instance.

Ces coûts sont significatifs. Ils ne sont pas automatiquement des preuves de surarchitecture : les builds multi-targets, les codecs isolés, les tests navigateur et les contrôles de sécurité ont des coûts intrinsèques.

---

## 9. Décisions d’architecture à prendre

1. **Converter :** quelle garantie exacte justifie l’instance chargée dans Logic alors que le worker exécute seul les conversions ?
2. **Core :** quelles familles client-only migrer maintenant, et lesquelles garder pour préserver les contrats communs ?
3. **Runtime commun :** quel type représente explicitement une ressource Document, Channel ou Space ?
4. **Effets :** comment représenter les effets de persistance et de preview de Murmure sans les convertir en snapshots documentaires ?
5. **Text / Draw :** quel contrat typographique Draw consomme-t-il sans que Text dépende de Draw ?
6. **CI primitives :** quels changements de fondations doivent déclencher le contrôle complet sur les dépendants ?

---

## 10. Conclusion

Ambre n’a pas besoin d’une refonte architecturale.

Ses frontières de sécurité, de synchronisation, de conversion et de déploiement sont globalement bien motivées. Les abstractions sophistiquées les plus coûteuses protègent généralement des invariants concrets.

Le travail prioritaire consiste à réaligner quelques frontières :

- unifier le runtime applicatif sans uniformiser les modèles ;
- séparer les fondations de vue du renderer GPU ;
- terminer l’extraction client-only de Core ;
- retirer les dépendances applicatives croisées et les vocabulaires de transport mal placés ;
- supprimer les instances et couches qui n’apportent plus de garantie effective.

**La bonne stratégie est une série de corrections localisées, vérifiées par les invariants et les tests existants. Pas une simplification globale.**

---

## 11. Points à trancher avant le refacto

Ajoutés le 28 décembre 2026, après relecture de l'audit et des specs du même jour. Chaque constat dont une story est tirée a été vérifié dans le code. Aucun de ces points ne bloque les stories de fonctionnalités.

### 11.1 Décisions du propriétaire

1. **Livraison d'un événement à une vue.** `BUS-044` demande qu'un événement atteigne chaque vue de son document une fois. `BUS-058` et `BUS-065` disent « au plus une fois », ce qui permet d'en perdre un. `BUS-038`, `BUS-039` et `BUS-041` interdisent pourtant une perte silencieuse. *Recommandation :* exactement une fois tant que la vue est ouverte.
2. **Partage entre `ambre-text` et `ambre-draw`.** `ambre-text` doit posséder la mise en forme du texte, mais `ambre-draw` contient déjà `shaping.rs`, `text.rs` et `face.rs`. *Recommandation :* ces fichiers rejoignent `ambre-text`, et `ambre-draw` consomme son contrat typographique, sans dépendance inverse (section 4.10).
3. **Modules de `ambre-canvas` sans destination.** `ARCH-162` ne lui laisse que le rendu GPU et la boucle de frame. Rien ne dit où vont `fonts.rs`, `video.rs`, `fatal.rs`, `perf.rs` et `host.rs`. Murmure utilise les types de `video.rs` : sans réponse, il ne peut pas quitter `ambre-canvas`. *Recommandation :* `ambre-draw` pour la vidéo ; les autres sont à examiner un par un.

### 11.2 À reprendre dans les specs quand les stories se réalisent

- **`BUS-027` et `BUS-064` se contredisent par construction.** La première décrit le plan de canal d'aujourd'hui, la seconde l'interdit demain. La story du runtime réécrit `BUS-002`, `BUS-027`, `BUS-044`, le mécanisme de `BUS-032` et `ambre-spec-murmure-engine.md`.
- **Des cibles sont écrites au présent.** C'est le cas de `AppResource`, `LogicCommand<A>` et `AppCommand::Murmure` dans `ambre-spec-message-bus.md`, de `ambre-theme` dans `ambre-spec-design-tokens.md`, et des trois nouvelles crates dans `ambre-spec-drawing-surface.md`. Aucune n'existe encore.
- **Des règles se répètent.** `BUS-058` redit `BUS-065` à `BUS-067`, et `BUS-056` à `BUS-062` redisent en grande partie `ARCH-156` à `ARCH-161`. Garder une seule des deux.
- **Des lignes portent encore plusieurs règles** : `ARCH-156`, `157`, `159`, `161` à `165`, et `BUS-054` à `BUS-062`. À scinder quand elles se vérifient.
- **`ambre-spec-machine-access.md` dit que l'API programmatique n'est pas spécifiée**, alors que `ambre-spec-programmatic-api.md` existe.

### 11.3 Calendrier et coûts

- **La campagne de tests manuels vient après le refacto.** Il touche le clavier, le texte et l'affichage des quatre applications : une validation faite avant serait à refaire. L'allègement du premier téléchargement vient aussi après, car le refacto déplace ce qu'il mesure.
- **Les petits déplacements passent d'abord**, puis les types communs, les fondations de vue et le runtime commun. Les deux derniers touchent presque toutes les crates : ils ne se font ni en même temps, ni à côté d'une story de fonctionnalité.
- **Le contrôle élargi des primitives peut coûter cher.** `ARCH-142` l'a limité aux crates modifiées pour cette raison. La story mesure d'abord ; un refus motivé la termine aussi.
- **L'instance de conversion de Logic** sert aussi à refuser un module illisible et à répondre aux commandes en attente. Ces deux garanties passent au Converter Thread avant sa suppression. `ARCH-125` disparaît avec elle.
