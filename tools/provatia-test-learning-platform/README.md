# Test learning platform

`provatia-test-learning-platform` is the learning platform from which the LTI tool's tests launch the tool. It registers one tool, and checks it as a learning platform does:

| It | With |
|---|---|
| Signs launches and deep linking requests | A key it generates at start |
| Creates a resource link, and its line item, for each content item of a deep linking response | The signature, verified with a key of the tool's key set |
| Grants access tokens for the score service, and keeps the scores posted | The client assertion, verified likewise, which names the deployment; that a user's score is at least a whole second later than the one before, as Moodle does |

## Use

In a test, `TestLearningPlatform` is the learning platform, `Browser` a browser without one, and `Clock` the time it issues and checks tokens by, which a test moves forward instead of waiting. For a browser's test it runs as a process, on `127.0.0.1:7300` or the address of `--listen`, and prints its issuer and the URLs to register it with:

```sh
cargo run --package provatia-test-learning-platform -- \
  --client-id provatia-tool --deployment-id deployment-1 \
  --login-url http://127.0.0.1:7200/login \
  --launch-url http://127.0.0.1:7200/launch \
  --key-set-url http://127.0.0.1:7200/jwks
```

## Endpoints

| Path | Serves |
|---|---|
| `GET /launch` | Begins a launch, as its [parameters](#parameters-of-a-launch) say |
| `GET /framed-launch` | A page that frames that launch, whose script keeps the values the tool stores with `lti.put_data` and answers `lti.get_data`, each origin's apart (LTI postMessage Storage, section 2) |
| `GET /deep-linking?user=&role=&locale=&files_only=` | Begins a deep linking request, which accepts resource links and line items, or with `files_only=true` files alone |
| `POST /deep-linking/return` | Creates the links of a response posted as `JWT` |
| `GET /jwks`, `GET /authorize`, `POST /token` | The key set, and the endpoints of OpenID Connect and OAuth 2.0 |
| `POST /lineitems/<link>/scores` | The score service of the line item of `link` |
| `GET /recorded-scores/<link>` | The scores recorded for `link`, in the order they arrived, as a JSON array |

### Parameters of a launch

| Parameter | Says |
|---|---|
| `user`, `link`, `role` | Who follows which resource link, as `Learner`, `Instructor`, or the institution role `InstitutionLearner` |
| `line_item=true` | The launch declares a line item for the link |
| `anonymous=true`, `numeric_subject=true` | Its ID token has no subject claim, or one that is a JSON number |
| `locale` | The language tag of its launch presentation claim, which a deep linking request takes too |
| `storage_target` | The frame named as `lti_storage_target`, whose postMessage storage is offered |
