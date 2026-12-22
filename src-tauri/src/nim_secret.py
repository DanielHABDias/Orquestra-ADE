"""Private libsecret bridge. Only the inference backend requests the secret."""
import hashlib
import os
import sys
import gi
gi.require_version("Secret", "1")
from gi.repository import Secret

def main(action):
    schema = Secret.Schema.new("com.orquestra.ade.Nvidia", Secret.SchemaFlags.NONE,
                               {"scope": Secret.SchemaAttributeType.STRING})
    directory = os.getenv("ORQUESTRA_DATA_DIR")
    attrs = {"scope": hashlib.sha256(os.fsencode(os.path.abspath(directory))).hexdigest()
             if directory else "desktop"}
    service = Secret.Service.get_sync(Secret.ServiceFlags.OPEN_SESSION, None)
    collection = Secret.Collection.for_alias_sync(service, Secret.COLLECTION_DEFAULT,
                                                  Secret.CollectionFlags.NONE, None)
    if not collection or collection.get_locked():
        return 1
    def items():
        return collection.search_sync(schema, attrs, Secret.SearchFlags.ALL, None)
    if action == "save":
        value = sys.stdin.read()
        if not value or not Secret.password_store_sync(schema, attrs, Secret.COLLECTION_DEFAULT,
                                                       "Orquestra ADE · NVIDIA NIM", value, None):
            return 1
        if not items():
            return 1
    elif action == "remove":
        for item in items():
            if not item.delete_sync(None):
                return 1
        if items():
            return 1
    elif action == "read":
        matches = items()
        if matches:
            item = matches[0]
            if item.get_locked() or not item.load_secret_sync(None):
                return 1
            sys.stdout.write(item.get_secret().get_text())
    elif action == "status":
        sys.stdout.write("1" if items() else "0")
    else:
        return 1
    return 0

try:
    sys.exit(main(sys.argv[1]))
except Exception:
    sys.exit(1)
