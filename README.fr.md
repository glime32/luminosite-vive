# luminosite-vive

On tient la touche de luminosité et l'écran suit tout de suite. Pour les portables sous Linux avec KDE Plasma. [English version](README.md)

Sur mon Lenovo Yoga, le firmware répète la touche toutes les 230 ms et KDE avance de 5 % à chaque fois : 5 secondes pour aller de la pleine luminosité à rien.

- À partir du troisième appui rapproché, chaque appui compte pour trois : 15 % d'un coup.
- Un ou deux petits appuis avancent toujours de 5 %.
- Sous 5 %, chaque appui fait 1 %, et une touche tenue s'arrête d'abord à 5 % au lieu de sauter à 0.

Le programme prend le périphérique « Video Bus », d'où viennent ces touches, et le recopie sur un clavier virtuel. S'il s'arrête, le périphérique est rendu et les touches marchent comme avant. Il dort tant qu'aucune touche n'est pressée.

## Installer

**Télécharger :** [dernière version](https://github.com/glime32/luminosite-vive/releases/latest), déjà compilé pour Linux x86-64.

```sh
git clone https://github.com/glime32/luminosite-vive
cd luminosite-vive
cargo build --release
pkexec sh $PWD/installer.sh             # --retirer pour l'enlever
```

L'installeur vérifie que le service tourne, et l'enlève sinon. Pour changer la taille des pas, modifier le nombre à la fin de `ExecStart` dans `/etc/systemd/system/luminosite-vive.service` (3 au départ).

Il tourne en root, parce que lire un périphérique d'entrée le demande. Si les touches de luminosité ne viennent pas de « Video Bus » (voir `libinput list-devices`), il ne sert à rien. Écrit en Rust, `cargo test` lance 5 essais.
