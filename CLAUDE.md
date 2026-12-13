# SAND FIGHT

## Commentaires

Le code doit être auto-explicatif grâce au nommage, à la structure et à l'organisation.

Interdit dans le code, les tests, les scripts et les fichiers de configuration :

- tout commentaire (`//`, `/* */`, `/** */`, `///`, `<!-- -->`, `#`, commentaires CSS) expliquant ce que fait le code, pourquoi il le fait ou documentant une implémentation ;
- le code commenté ;
- les marqueurs `TODO` et `FIXME`.

Exceptions : les directives strictement nécessaires au fonctionnement d'un outil, par exemple `eslint-disable`, `@ts-expect-error`, `svelte-ignore` ou `prettier-ignore`.

- Ne pas supprimer une directive d'outil existante lorsqu'elle est réellement nécessaire.
- N'ajouter une directive qu'en dernier recours, lorsque l'erreur ne peut pas être corrigée proprement.

Les explications destinées aux développeurs vont dans la réponse, la documentation dédiée ou le message de commit, jamais dans le code.

## Textes et caractères

Utiliser uniquement des caractères ASCII dans le code, les textes de l'interface et les fichiers de configuration, à l'exception des accents français usuels :

`é è ê ë à â ä ù û ü î ï ô ö ç` et leurs équivalents majuscules.

Ne jamais utiliser directement de caractères Unicode décoratifs, typographiques ou graphiques : tirets cadratins et demi-cadratins, guillemets typographiques, flèches, puces Unicode, symboles décoratifs, emojis, espaces typographiques et tout autre caractère Unicode non nécessaire.

- Lorsqu'un symbole non français est réellement nécessaire dans l'interface, utiliser son entité HTML : `&copy;`, `&middot;`, `&nbsp;`.
- Ne pas utiliser d'entité HTML pour contourner la règle lorsqu'un caractère ASCII suffit.
- Pour les icônes d'interface, utiliser exclusivement les icônes Lucide déjà disponibles dans le projet. Ne jamais remplacer une icône Lucide par un caractère Unicode, un emoji ou un symbole textuel.

Cette règle concerne les fichiers créés ou modifiés par l'agent. Ne pas modifier inutilement des fichiers générés, vendor ou externes uniquement pour corriger leur encodage.
