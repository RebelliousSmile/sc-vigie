---
status: todo
---

# Instruction: Affichage et documentation

## Tasks to do

1. `main.rs` : colonne « note » (lettre, points, couverture, version de formule, « dont N dérogés ») dans `vigie status` et `vigie site list` ; la phrase de cadrage dans l'aide de la commande ; « aucune lettre (couverture N %) » quand il n'y en a pas.
2. `api.rs` : champs additifs optionnels `score` dans `GET /api/v1/overview` et `/sites/{id}` (points, lettre ou null, couverture, catégories, version, tendance à 30 jours) ; aucun champ existant modifié.
3. `docs/api-console.md`, `README.md` (tableau des commandes) et `CHANGELOG.md`.
4. Vérifier que le client console existant ignore les champs inconnus.

## Test acceptance criteria

| Task | Acceptance criteria |
| ---- | ------------------- |
| 1 | Sortie de `status` testée sur un site sain, un site sous le seuil de couverture et un site plafonné, avec fixtures « site A » et « site B » |
| 2 | Les schémas existants passent sans changement ; le nouveau champ est absent ou nul pour un site jamais évalué |
| 3 | Les exemples de la documentation n'utilisent que « site A », « site B » et des IP RFC 5737 |
| 4 | Les tests de l'application console passent sur une réponse contenant `score` |
