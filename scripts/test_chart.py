"""Tests of `scripts/chart.py`: each fault the gate names, on objects built here.

The renders of the chart itself run in `just chart-check`, which needs Helm.
These tests need PyYAML alone.
"""

from __future__ import annotations

import copy
import unittest

import chart

DIGEST = "sha256:" + "a" * 64
STORE = "postgres:16.15-alpine@" + DIGEST


def container(name: str, image: str, **extra: object) -> dict:
    return {
        "name": name,
        "image": image,
        "securityContext": {
            "runAsNonRoot": True,
            "allowPrivilegeEscalation": False,
            "readOnlyRootFilesystem": True,
            "capabilities": {"drop": ["ALL"]},
        },
        **extra,
    }


def workload(comp: str, image: str, kind: str = "Deployment", **pod: object) -> dict:
    labels = {"app.kubernetes.io/component": comp}
    return {
        "kind": kind,
        "metadata": {"name": f"ambre-{comp}", "labels": labels},
        "spec": {
            "replicas": 1,
            "template": {
                "metadata": {"labels": labels},
                "spec": {
                    "automountServiceAccountToken": False,
                    "securityContext": {
                        "runAsNonRoot": True,
                        "runAsUser": 999,
                        "seccompProfile": {"type": "RuntimeDefault"},
                    },
                    "containers": [container(comp, image)],
                    **pod,
                },
            },
        },
    }


def sfu() -> dict:
    obj = workload("sfu", "ghcr.io/x/sfu:1.0.0", hostNetwork=True)
    obj["spec"]["template"]["spec"]["containers"][0]["ports"] = [
        {"name": "signal", "containerPort": 3480},
        {"name": "media", "containerPort": 3481, "protocol": "UDP"},
    ]
    return obj


def service(comp: str, ports: list[dict], kind: str = "ClusterIP") -> dict:
    return {
        "kind": "Service",
        "metadata": {"name": f"ambre-{comp}"},
        "spec": {"type": kind, "selector": {"app.kubernetes.io/component": comp}, "ports": ports},
    }


def stack() -> list[dict]:
    return [
        workload("relay", "ghcr.io/x/relay:1.0.0"),
        workload("postgres", STORE, kind="StatefulSet"),
        sfu(),
        service("sfu", [{"name": "signal", "port": 3480, "targetPort": "signal"}]),
    ]


COMPOSE = {"postgres": STORE}


class ObjectsTest(unittest.TestCase):
    def faults(self, objects: list[dict], release: bool = False) -> list[str]:
        return chart.check_objects(objects, COMPOSE, release)

    def test_a_sound_stack_holds(self) -> None:
        self.assertEqual(self.faults(stack()), [])

    def test_a_container_that_keeps_a_capability_fails(self) -> None:
        objects = stack()
        sc = objects[0]["spec"]["template"]["spec"]["containers"][0]["securityContext"]
        sc["capabilities"] = {"drop": ["ALL"], "add": ["NET_ADMIN"]}
        self.assertIn("keeps a capability", " ".join(self.faults(objects)))

    def test_a_writable_root_and_a_root_user_fail(self) -> None:
        objects = stack()
        objects[0]["spec"]["template"]["spec"]["containers"][0]["securityContext"].update(
            readOnlyRootFilesystem=False, runAsUser=0
        )
        text = " ".join(self.faults(objects))
        self.assertIn("writes its root filesystem", text)
        self.assertIn("may run as root", text)

    def test_a_service_account_token_fails(self) -> None:
        objects = stack()
        del objects[0]["spec"]["template"]["spec"]["automountServiceAccountToken"]
        self.assertIn("service account token", " ".join(self.faults(objects)))

    def test_a_secret_spelled_out_fails_and_a_reference_holds(self) -> None:
        objects = stack()
        c = objects[0]["spec"]["template"]["spec"]["containers"][0]
        c["env"] = [{"name": "DATABASE_URL", "value": "postgres://ambre:$(POSTGRES_PASSWORD)@db/ambre"}]
        self.assertEqual(self.faults(objects), [])
        c["env"] = [{"name": "JWT_SIGNING_SEED", "value": "00ff"}]
        self.assertIn("spells a secret out", " ".join(self.faults(objects)))

    def test_a_secret_the_chart_writes_fails(self) -> None:
        objects = [*stack(), {"kind": "Secret", "metadata": {"name": "ambre"}}]
        self.assertIn("writes the Secret", " ".join(self.faults(objects)))

    def test_an_sfu_off_the_network_of_its_node_fails(self) -> None:
        objects = stack()
        objects[2]["spec"]["template"]["spec"]["hostNetwork"] = False
        self.assertIn("off the network of its node", " ".join(self.faults(objects)))

    def test_two_sfu_pods_fail(self) -> None:
        objects = stack()
        objects[2]["spec"]["replicas"] = 2
        self.assertIn("not one pod", " ".join(self.faults(objects)))

    def test_a_load_balancer_before_the_sfu_fails(self) -> None:
        objects = [*stack(), service("sfu", [{"port": 3481, "protocol": "UDP"}], "LoadBalancer")]
        text = " ".join(self.faults(objects))
        self.assertIn("LoadBalancer Service fronts the SFU", text)
        self.assertIn("carries the media port", text)

    def test_a_store_image_off_the_compose_file_fails(self) -> None:
        objects = stack()
        objects[1]["spec"]["template"]["spec"]["containers"][0]["image"] = "postgres:16.15-alpine"
        self.assertIn("names no digest", " ".join(self.faults(objects)))
        objects[1]["spec"]["template"]["spec"]["containers"][0]["image"] = "postgres:17.1-alpine@" + DIGEST
        self.assertIn("not the image of the compose file", " ".join(self.faults(objects)))

    def test_a_release_names_each_image_of_ambre_by_digest(self) -> None:
        self.assertIn("relay/relay: ghcr.io/x/relay:1.0.0 names no digest", self.faults(stack(), True))
        objects = copy.deepcopy(stack())
        for i in (0, 2):
            name = objects[i]["metadata"]["labels"]["app.kubernetes.io/component"]
            objects[i]["spec"]["template"]["spec"]["containers"][0]["image"] = f"ghcr.io/x/{name}@{DIGEST}"
        self.assertEqual(self.faults(objects, True), [])


def labelled(comp: str) -> dict:
    obj = workload(comp, STORE)
    obj["spec"]["template"]["metadata"]["labels"] = {
        "app.kubernetes.io/name": "ambre",
        "app.kubernetes.io/instance": "ambre",
        "app.kubernetes.io/component": comp,
    }
    return obj


def peer(comp: str) -> dict:
    return {"podSelector": {"matchLabels": labelled(comp)["spec"]["template"]["metadata"]["labels"]}}


def policy(selector: dict, types: list[str], **rules: object) -> dict:
    return {"kind": "NetworkPolicy", "spec": {"podSelector": selector, "policyTypes": types, **rules}}


def network() -> list[dict]:
    """A relay and its database: everything denied, then the one flow between them."""
    release = {"matchLabels": {"app.kubernetes.io/name": "ambre", "app.kubernetes.io/instance": "ambre"}}
    return [
        labelled("relay"),
        labelled("postgres"),
        sfu(),
        policy(release, ["Ingress", "Egress"]),
        policy(peer("relay")["podSelector"], ["Egress"], egress=[{"to": [peer("postgres")], "ports": [{"port": 5432}]}]),
        policy(
            peer("postgres")["podSelector"],
            ["Ingress"],
            ingress=[{"from": [peer("relay")], "ports": [{"protocol": "TCP", "port": 5432}]}],
        ),
    ]


TABLE = {("relay", "egress", "postgres", "TCP/5432"), ("postgres", "ingress", "relay", "TCP/5432")}


class NetworkTest(unittest.TestCase):
    def test_a_stack_that_admits_its_table_alone_holds(self) -> None:
        self.assertEqual(chart.check_network(network(), TABLE), [])

    def test_a_pod_no_policy_isolates_fails(self) -> None:
        objects = [o for o in network() if o["kind"] != "NetworkPolicy" or "Egress" not in o["spec"]["policyTypes"]]
        self.assertIn("postgres: no NetworkPolicy isolates its egress", chart.check_network(objects, TABLE))

    def test_a_database_open_to_every_pod_fails(self) -> None:
        objects = network()
        objects[5]["spec"]["ingress"][0]["from"] = [{"podSelector": {}}]
        faults = chart.check_network(objects, TABLE)
        self.assertIn("which the flow table does not name", " ".join(faults))
        self.assertIn("postgres: its ingress refuses relay on TCP/5432, which the flow table names", faults)

    def test_a_rule_with_no_peer_admits_anywhere(self) -> None:
        objects = network()
        del objects[5]["spec"]["ingress"][0]["from"]
        self.assertIn(
            "postgres: its ingress admits anywhere on TCP/5432, which the flow table does not name",
            chart.check_network(objects, TABLE),
        )

    def test_an_address_block_with_the_cluster_in_it_is_no_public_peer(self) -> None:
        objects = network()
        objects[4]["spec"]["egress"].append(
            {"to": [{"ipBlock": {"cidr": "0.0.0.0/0", "except": ["169.254.0.0/16"]}}], "ports": [{"port": 443}]}
        )
        self.assertIn(
            "relay: its egress admits ipBlock 0.0.0.0/0 on TCP/443, which the flow table does not name",
            chart.check_network(objects, TABLE),
        )

    def test_the_sfu_on_the_network_of_its_node_is_out_of_the_table(self) -> None:
        self.assertNotIn("sfu", " ".join(chart.check_network(network(), TABLE)))

    def test_the_table_of_a_render_follows_its_stores(self) -> None:
        stores = {"web", "relay", "postgres", "redis", "garage"}
        inside = chart.flows_table(stores, acme=True, external=False, nodes=chart.NODE_CIDRS)
        outside = chart.flows_table({"web", "relay"}, acme=False, external=True, nodes=chart.NODE_CIDRS)
        self.assertIn(("postgres", "ingress", "relay", "TCP/5432"), inside)
        self.assertIn(("web", "egress", "public", "TCP/443"), inside)
        self.assertNotIn(("web", "egress", "public", "TCP/443"), outside)
        self.assertIn(("relay", "egress", "ipBlock 192.0.2.10/32", "TCP/5432"), outside)
        self.assertFalse({f for f in outside if "postgres" in f})


def signalling(rule: dict) -> list[dict]:
    """A web server whose policy opens the signalling port of the SFU under `rule`."""
    web = {"matchLabels": labelled("web")["spec"]["template"]["metadata"]["labels"]}
    return [
        labelled("web"),
        sfu(),
        policy(web, ["Ingress", "Egress"], egress=[{**rule, "ports": [{"protocol": "TCP", "port": 3480}]}]),
    ]


SIGNAL = {("web", "egress", "ipBlock 192.0.2.0/24", "TCP/3480")}


class SignallingTest(unittest.TestCase):
    """`SRV-361`: the web server reaches the signalling of the SFU on the nodes alone."""

    def test_the_blocks_of_the_nodes_alone_hold(self) -> None:
        objects = signalling({"to": [{"ipBlock": {"cidr": "192.0.2.0/24"}}]})
        self.assertEqual(chart.check_network(objects, SIGNAL), [])

    def test_the_port_open_on_every_address_fails(self) -> None:
        faults = chart.check_network(signalling({}), SIGNAL)
        self.assertIn("web: its egress admits anywhere on TCP/3480, which the flow table does not name", faults)
        self.assertIn("web: its egress refuses ipBlock 192.0.2.0/24 on TCP/3480, which the flow table names", faults)

    def test_the_port_open_on_the_internet_fails(self) -> None:
        public = [{"ipBlock": {"cidr": cidr, "except": sorted(ex)}} for cidr, ex in chart.PRIVATE.items()]
        faults = chart.check_network(signalling({"to": public}), SIGNAL)
        self.assertIn("web: its egress admits public on TCP/3480, which the flow table does not name", faults)

    def test_a_block_wider_than_the_nodes_fails(self) -> None:
        faults = chart.check_network(signalling({"to": [{"ipBlock": {"cidr": "192.0.0.0/8"}}]}), SIGNAL)
        self.assertIn("web: its egress admits ipBlock 192.0.0.0/8 on TCP/3480, which the flow table does not name", faults)

    def test_the_table_names_each_block_of_the_nodes(self) -> None:
        table = chart.flows_table({"web", "relay"}, acme=False, external=False, nodes=chart.NODE_CIDRS)
        ports = {f for f in table if f[3] == "TCP/3480"}
        self.assertEqual(ports, {("web", "egress", f"ipBlock {c}", "TCP/3480") for c in chart.NODE_CIDRS})

    def test_the_refusals_name_no_block_and_each_whole_family(self) -> None:
        self.assertIn([], chart.NODE_REFUSALS)
        self.assertIn(["0.0.0.0/0"], chart.NODE_REFUSALS)
        self.assertIn(["::/0"], chart.NODE_REFUSALS)


class NodesTest(unittest.TestCase):
    def test_a_node_inside_the_blocks_holds(self) -> None:
        self.assertEqual(chart.nodes_outside(["172.16.0.0/12"], ["172.18.0.2"]), [])

    def test_a_node_outside_the_blocks_fails(self) -> None:
        self.assertEqual(
            chart.nodes_outside(["172.16.0.0/12"], ["192.168.49.2"]),
            ["node address 192.168.49.2 lies outside networkPolicy.nodeCidrs ['172.16.0.0/12']"],
        )

    def test_a_cluster_with_no_node_address_fails(self) -> None:
        self.assertEqual(chart.nodes_outside(["172.16.0.0/12"], []), ["the cluster lists no address of a node"])

    def test_the_test_values_name_a_block_of_nodes(self) -> None:
        values = chart.yaml.safe_load(chart.TEST_VALUES.read_text())
        self.assertTrue(values["networkPolicy"]["nodeCidrs"])


def mount(name: str, path: str, **extra: object) -> dict:
    return {"name": name, "mountPath": path, **extra}


def web() -> dict:
    """A web workload that serves a copy its init containers patch (`SRV-365`)."""
    obj = workload("web", "ghcr.io/x/web:1.0.0")
    spec = obj["spec"]["template"]["spec"]
    spec["containers"][0]["volumeMounts"] = [mount("site", "/srv/ambre", readOnly=True)]
    ref = {"secretKeyRef": {"name": "ambre", "key": "thread-link-key"}}
    copy_files = container(
        "web-files",
        "ghcr.io/x/web:1.0.0",
        command=["/bin/sh", "-c", "cp -R /srv/ambre/. /site/"],
        volumeMounts=[mount("site", "/site")],
    )
    patch = container(
        "link-key",
        "ghcr.io/x/init:1.0.0",
        env=[{"name": "THREAD_LINK_KEY", "valueFrom": ref}],
        command=["python3", "/opt/ambre/link_key.py", "patch", "/site"],
        volumeMounts=[mount("site", "/site")],
    )
    spec["initContainers"] = [copy_files, patch]
    return obj


class LinkKeyTest(unittest.TestCase):
    """`SRV-365`: the web pod serves a copy patched with the key of the Secret."""

    def inits(self, obj: dict) -> list[dict]:
        return obj["spec"]["template"]["spec"]["initContainers"]

    def faults(self, obj: dict) -> str:
        return " ".join(chart.check_link_key([obj]))

    def test_a_web_pod_that_patches_its_copy_holds(self) -> None:
        self.assertEqual(chart.check_link_key([*stack(), web()]), [])

    def test_a_web_pod_with_no_init_container_fails(self) -> None:
        obj = web()
        del obj["spec"]["template"]["spec"]["initContainers"]
        self.assertIn("serves an empty slot", self.faults(obj))

    def test_a_web_server_that_serves_its_image_fails(self) -> None:
        obj = web()
        obj["spec"]["template"]["spec"]["containers"][0]["volumeMounts"] = []
        self.assertIn("from its image", self.faults(obj))

    def test_a_patch_before_the_copy_fails(self) -> None:
        obj = web()
        self.inits(obj).reverse()
        self.assertIn("runs before", self.faults(obj))

    def test_a_copy_of_another_image_or_of_another_volume_fails(self) -> None:
        obj = web()
        self.inits(obj)[0]["image"] = "busybox:1"
        self.assertIn("another image", self.faults(obj))
        obj = web()
        self.inits(obj)[0]["volumeMounts"] = [mount("tmp", "/site")]
        self.assertIn("does not copy", self.faults(obj))

    def test_a_patch_of_another_volume_or_with_no_patch_fails(self) -> None:
        obj = web()
        self.inits(obj)[1]["volumeMounts"] = [mount("tmp", "/site")]
        self.assertIn("runs no", self.faults(obj))
        obj = web()
        self.inits(obj)[1]["command"] = ["/bin/true"]
        self.assertIn("runs no", self.faults(obj))

    def test_a_patch_from_the_web_image_or_in_dev_mode_fails(self) -> None:
        obj = web()
        self.inits(obj)[1]["image"] = "ghcr.io/x/web:1.0.0"
        self.assertIn("carries no patch", self.faults(obj))
        obj = web()
        self.inits(obj)[1]["command"].append("--dev")
        self.assertIn("development key", self.faults(obj))

    def test_a_key_of_another_source_or_an_optional_one_fails(self) -> None:
        obj = web()
        ref = self.inits(obj)[1]["env"][0]["valueFrom"]["secretKeyRef"]
        ref["optional"] = True
        self.assertIn("is optional", self.faults(obj))
        ref.pop("optional")
        ref["key"] = "thread-link-seed"
        self.assertIn("does not come from", self.faults(obj))

    def test_a_render_with_no_web_server_fails(self) -> None:
        self.assertIn("0 web workloads", " ".join(chart.check_link_key(stack())))


def pods(init: dict, web_state: dict) -> dict:
    """The web pods of a cluster, as `kubectl get pods -o json` prints them."""
    status = {
        "initContainerStatuses": [{"name": "web-files", "state": {"terminated": {"exitCode": 0}}}, {"name": "link-key", **init}],
        "containerStatuses": [{"name": "web", "ready": False, "state": web_state}],
    }
    return {"items": [{"metadata": {"name": "ambre-web-1"}, "status": status}]}


FAILED = {"state": {"waiting": {"reason": "CrashLoopBackOff"}}, "lastState": {"terminated": {"exitCode": 1}}}
WAITING = {"waiting": {"reason": "PodInitializing"}}
REASON = "names the development key"
LOG = f"link_key: THREAD_LINK_KEY {REASON}, under which any member signs a receipt"


class LinkKeyRefusalTest(unittest.TestCase):
    """`SRV-368`: the verdict of `chart.py link-key refuse` on a cluster."""

    def test_a_failed_init_whose_log_says_why_holds(self) -> None:
        self.assertEqual(chart.link_key_faults(pods(FAILED, WAITING), LOG, REASON), [])

    def test_a_web_server_that_runs_fails(self) -> None:
        running = pods({"state": {"terminated": {"exitCode": 0}}}, {"running": {}})
        text = " ".join(chart.link_key_faults(running, LOG, REASON))
        self.assertIn("runs under a key the patch refuses", text)
        self.assertIn("failed", text)

    def test_a_log_that_says_another_reason_fails(self) -> None:
        text = " ".join(chart.link_key_faults(pods(FAILED, WAITING), "link_key: no link key slot", REASON))
        self.assertIn("does not say why", text)

    def test_the_termination_message_keeps_the_reason_past_a_restart(self) -> None:
        restarted = {"state": {"waiting": {"reason": "CrashLoopBackOff"}}, "lastState": {"terminated": {"exitCode": 1, "message": LOG}}}
        self.assertIn(REASON, chart.termination_messages(pods(restarted, WAITING)))
        self.assertNotIn(REASON, chart.termination_messages(pods(FAILED, WAITING)))

    def test_the_chart_keeps_the_log_of_a_refused_patch(self) -> None:
        template = (chart.ROOT / "deploy/chart/ambre/templates/web.yaml").read_text()
        patch = template[template.index("- name: link-key") : template.index("containers:\n        - name: web")]
        self.assertIn("terminationMessagePolicy: FallbackToLogsOnError", patch)

    def test_each_refusal_plants_a_key_the_patch_refuses(self) -> None:
        for planted, reason in chart.REFUSALS:
            with self.subTest(reason=reason):
                self.assertIn(reason, chart.link_key.key_refusal(planted, dev=False) or "")

    def test_a_cluster_with_no_web_pod_fails(self) -> None:
        self.assertIn("no web pod", " ".join(chart.link_key_faults({"items": []}, LOG, REASON)))


class ProbeTest(unittest.TestCase):
    TARGETS = {"ambre-postgres:5432": False, "ambre-web:443": True}

    def test_a_refusal_beside_an_open_entry_holds(self) -> None:
        out = "ambre-postgres 5432 0\nambre-web 443 1\n"
        self.assertEqual(chart.probe_faults("p", out, self.TARGETS), [])

    def test_a_database_the_probe_reaches_fails(self) -> None:
        out = "ambre-postgres 5432 1\nambre-web 443 1\n"
        self.assertEqual(
            chart.probe_faults("p", out, self.TARGETS),
            ["p: reached ambre-postgres:5432, which the flow table does not name"],
        )

    def test_a_refusal_with_a_closed_entry_proves_nothing(self) -> None:
        out = "ambre-postgres 5432 0\nambre-web 443 0\n"
        self.assertIn("so a refusal proves nothing", " ".join(chart.probe_faults("p", out, self.TARGETS)))

    def test_a_target_with_no_answer_fails(self) -> None:
        self.assertIn("no answer for ambre-postgres:5432", " ".join(chart.probe_faults("p", "", self.TARGETS)))


RELEASE = {
    "jobs": {
        "images": {
            "strategy": {"matrix": {"target": ["relay", "sfu", "web", "init"]}},
            "steps": [{"uses": "docker/build-push-action@abc", "with": {"push": True}}],
        },
        "chart": {
            "needs": ["client-digest", "images"],
            "steps": [
                {"run": "python3 scripts/chart.py pin 1.0.0 relay=x"},
                {"run": "python3 scripts/chart.py check --release"},
                {"run": "helm push target/chart/ambre-1.0.0.tgz oci://ghcr.io/x/charts"},
            ],
        },
    }
}


class ReleaseTest(unittest.TestCase):
    def test_the_release_workflow_holds(self) -> None:
        self.assertEqual(chart.check_release(RELEASE), [])

    def test_a_release_without_the_sfu_image_fails(self) -> None:
        wf = copy.deepcopy(RELEASE)
        wf["jobs"]["images"]["strategy"]["matrix"]["target"] = ["relay", "web"]
        self.assertEqual(chart.check_release(wf), ["the release builds no sfu image"])

    def test_a_release_that_pushes_nothing_fails(self) -> None:
        wf = copy.deepcopy(RELEASE)
        wf["jobs"]["images"]["steps"][0]["with"]["push"] = False
        self.assertEqual(chart.check_release(wf), ["the release pushes no image"])

    def test_a_chart_pushed_unpinned_fails(self) -> None:
        wf = copy.deepcopy(RELEASE)
        del wf["jobs"]["chart"]["steps"][0]
        self.assertEqual(chart.check_release(wf), ["the release pins no digest into the chart"])

    def test_the_workflow_of_the_repository_holds(self) -> None:
        workflow = chart.yaml.safe_load(chart.RELEASE.read_text())
        self.assertEqual(chart.check_release(workflow), [])


VALUES = """images:
  registry: ghcr.io/x
  relay:
    repository: relay
    digest: ""
  sfu:
    repository: sfu
    digest: ""
relay:
  digest: keep
"""


class PinTest(unittest.TestCase):
    def test_each_digest_lands_under_its_image_alone(self) -> None:
        out = chart.pin_values(VALUES, {"relay": "sha256:1", "sfu": "sha256:2"})
        self.assertIn('  relay:\n    repository: relay\n    digest: "sha256:1"\n', out)
        self.assertIn('  sfu:\n    repository: sfu\n    digest: "sha256:2"\n', out)
        self.assertIn("relay:\n  digest: keep\n", out)

    def test_an_image_without_a_digest_field_fails(self) -> None:
        with self.assertRaises(SystemExit):
            chart.pin_values(VALUES, {"web": "sha256:3"})

    def test_the_chart_takes_the_version_of_the_release(self) -> None:
        out = chart.pin_chart('name: ambre\nversion: 0.0.0\nappVersion: "0.0.0"\n', "1.2.3")
        self.assertEqual(out, 'name: ambre\nversion: 1.2.3\nappVersion: "1.2.3"\n')

    def test_the_values_of_the_repository_pin_every_image(self) -> None:
        digests = {name: DIGEST for name in chart.AMBRE_IMAGES}
        out = chart.pin_values((chart.CHART / "values.yaml").read_text(), digests)
        self.assertEqual(out.count(f'digest: "{DIGEST}"'), len(chart.AMBRE_IMAGES))


if __name__ == "__main__":
    unittest.main()


class SecretArgvTest(unittest.TestCase):
    """`SRV-400`: no secret rides on a command line a local user lists."""

    def pod(self, args: list[str]) -> list[dict]:
        container = {"name": "redis", "command": ["sh", "-c", "exec redis-server -"], "args": args}
        return [{"kind": "Deployment", "metadata": {"name": "r"}, "spec": {"template": {"spec": {"containers": [container]}}}}]

    def test_a_secret_the_kubelet_writes_into_the_arguments_fails(self) -> None:
        self.assertEqual(
            chart.argv_secret_faults(self.pod(["--requirepass", "$(REDIS_PASSWORD)"])),
            ["r/redis: the command line names the secret REDIS_PASSWORD"],
        )

    def test_a_variable_the_shell_reads_from_the_environment_passes(self) -> None:
        self.assertEqual(chart.argv_secret_faults(self.pod(["$REDIS_PASSWORD", "$(DOMAIN)"])), [])

    def test_a_compose_secret_on_a_command_line_fails(self) -> None:
        compose = {"services": {"coturn": {"command": ["--static-auth-secret=${TURN_SECRET}", "--realm=${AMBRE_DOMAIN}"]}}}
        self.assertEqual(chart.compose_argv_faults(compose), ["compose coturn: the command line names the secret TURN_SECRET"])

    def test_an_escaped_variable_of_compose_passes(self) -> None:
        compose = {"services": {"redis": {"command": ["sh", "-c", "printf %s \"$${REDIS_PASSWORD}\""]}}}
        self.assertEqual(chart.compose_argv_faults(compose), [])

    def test_the_compose_file_holds(self) -> None:
        import yaml

        self.assertEqual(chart.compose_argv_faults(yaml.safe_load(chart.COMPOSE.read_text())), [])


class ProxyTest(unittest.TestCase):
    """`SRV-399`: the web server reads a PROXY header from the named load balancers alone."""

    LISTENER = "{\n\tservers :8443 {\n\t\tlistener_wrappers {\n\t\t\tproxy_protocol {\n\t\t\t\tallow 10.0.0.0/16\n\t\t\t}\n\t\t\ttls\n\t\t}\n\t}\n}\n"

    def test_the_named_blocks_alone_pass(self) -> None:
        self.assertEqual(chart.proxy_faults(self.LISTENER, ["10.0.0.0/16"]), [])

    def test_a_listener_with_other_blocks_fails(self) -> None:
        self.assertEqual(len(chart.proxy_faults(self.LISTENER, ["10.0.0.0/16", "2001:db8::/48"])), 1)

    def test_no_listener_behind_a_named_balancer_fails(self) -> None:
        self.assertEqual(len(chart.proxy_faults("{\n}\n", ["10.0.0.0/16"])), 1)

    def test_a_listener_with_no_balancer_named_fails(self) -> None:
        self.assertEqual(len(chart.proxy_faults(self.LISTENER, [])), 1)
