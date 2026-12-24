# Les fournisseurs de modèles de langage : comment leur API se demande (relevé du 23/12/2026)

Ce que l'assistant (Configuration › Assistant) envoie à un fournisseur et lit de sa réponse :
`atelier/sources/envois/src/assistant.rs`. Ce sont des documents d'organismes privés : ici, les adresses et de courtes
citations ; les originaux, tels que servis, sont dans `reference-privee/sources/fournisseurs-de-modeles/` du dépôt privé.

| langue du moteur | document | URL |
|---|---|---|
| Messages (Anthropic) | la demande, la réponse | https://platform.claude.com/docs/en/api/messages.md |
| | appeler un outil, rendre son résultat | https://platform.claude.com/docs/en/agents-and-tools/tool-use/handle-tool-calls.md |
| | la liste des modèles | https://platform.claude.com/docs/en/api/models/list.md |
| | les erreurs | https://platform.claude.com/docs/en/api/errors.md |
| Responses (OpenAI) | appeler un outil | https://developers.openai.com/api/docs/guides/function-calling.md |
| | passer aux Responses, `store` | https://developers.openai.com/api/docs/guides/migrate-to-responses.md |
| | garder le raisonnement sans rien laisser chez OpenAI | https://developers.openai.com/api/docs/guides/reasoning.md |
| | le schéma entier | https://raw.githubusercontent.com/openai/openai-openapi/manual_spec/openapi.yaml |
| Chat Completions (les autres) | la forme commune | https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create/index.md |
| | Mistral | https://docs.mistral.ai/openapi.yaml |
| | Google (Gemini) | https://ai.google.dev/gemini-api/docs/openai.md.txt |

## Ce qu'on en lit

- **Anthropic** : « The response has a `stop_reason` of `tool_use` and one or more `tool_use` content blocks » ; le
  résultat se rend dans un bloc `tool_result`, dont `tool_use_id` est « The `id` of the `tool_use` block that this result
  answers ». La clé va dans `x-api-key`. Les modèles : « **GET** `/v1/models` ».
- **OpenAI** : un résultat est un `function_call_output`. Le moteur demande `store: false` : rien ne se garde chez le
  fournisseur au titre des Responses ; le raisonnement revient alors chiffré (« an `encrypted_content` property by
  default ») et se rend tel quel à la demande suivante.
- **Les autres** : `tool_calls`, puis un message `tool` avec son `tool_call_id`. Mistral sert « /v1/chat/completions » ;
  Google, « https://generativelanguage.googleapis.com/v1beta/openai/ ».
- **Ce qui ne s'y dit pas, et se demande à chacun** : le nom des modèles. Le moteur n'en écrit aucun ; il montre la liste
  que le fournisseur rend pour cette clé.
